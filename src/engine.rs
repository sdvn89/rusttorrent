use std::collections::HashSet;
use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Arc, RwLock, mpsc};
use std::thread;
use std::time::Duration;

use bytes::Bytes;
use eframe::egui;
use librqbit::api::ApiTorrentListOpts;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, Api, DhtSessionConfig, ListOnlyResponse,
    ListenerMode, ListenerOptions, Session, SessionOptions, SessionPersistenceConfig,
    TorrentStatsState,
};
use tokio::sync::mpsc as tokio_mpsc;
use tracing::{error, info, warn};

use crate::config::{AppSettings, session_data_dir};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TorrentStatusKind {
    Initializing,
    Downloading,
    Seeding,
    Paused,
    Error,
}

#[derive(Debug, Clone)]
pub struct TorrentSummary {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub output_folder: PathBuf,
    pub status: TorrentStatusKind,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub finished: bool,
    pub down_speed_mbps: f64,
    pub up_speed_mbps: f64,
    pub eta_seconds: Option<u64>,
    pub live_peers: u32,
    pub seen_peers: u32,
    pub total_pieces: u32,
    pub error: Option<String>,
}

impl TorrentSummary {
    pub fn progress_fraction(&self) -> f32 {
        if self.total_bytes == 0 {
            if self.finished { 1.0 } else { 0.0 }
        } else {
            (self.progress_bytes as f64 / self.total_bytes as f64).clamp(0.0, 1.0) as f32
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileEntrySnapshot {
    pub index: usize,
    pub name: String,
    pub length: u64,
    pub progress_bytes: u64,
    pub included: bool,
}

#[derive(Debug, Clone)]
pub struct PeerSnapshot {
    pub addr: String,
    pub client: String,
    pub proto: String,
    pub state: String,
    pub fetched_bytes: u64,
    pub uploaded_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct TorrentDetailSnapshot {
    pub id: usize,
    pub info_hash: String,
    pub name: String,
    pub output_folder: PathBuf,
    pub status: TorrentStatusKind,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub down_speed_mbps: f64,
    pub up_speed_mbps: f64,
    pub eta_seconds: Option<u64>,
    pub total_pieces: u32,
    pub live_peers: u32,
    pub live_seeders: u32,
    pub connecting_peers: u32,
    pub seen_peers: u32,
    pub error: Option<String>,
    pub files: Vec<FileEntrySnapshot>,
    pub peers: Vec<PeerSnapshot>,
}

#[derive(Debug, Clone, Default)]
pub struct SessionOverview {
    pub down_speed_mbps: f64,
    pub up_speed_mbps: f64,
    pub live_peers: u32,
    pub uptime_seconds: u64,
    pub dht_enabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EngineSnapshot {
    pub ready: bool,
    pub init_error: Option<String>,
    pub overview: SessionOverview,
    pub torrents: Vec<TorrentSummary>,
    pub selected_detail: Option<TorrentDetailSnapshot>,
}

#[derive(Debug, Clone)]
pub struct PreviewFile {
    pub index: usize,
    pub name: String,
    pub length: u64,
    pub included: bool,
}

#[derive(Debug, Clone)]
pub struct TorrentPreview {
    pub name: String,
    pub info_hash: String,
    pub default_folder: PathBuf,
    pub files: Vec<PreviewFile>,
    pub torrent_bytes: Bytes,
    pub seen_peers: Vec<SocketAddr>,
}

#[derive(Debug)]
pub enum EngineEvent {
    PreviewReady(TorrentPreview),
    PreviewError(String),
    Info(String),
    Error(String),
}

#[derive(Debug)]
pub enum EngineCommand {
    PreviewBytes {
        bytes: Bytes,
        default_folder: PathBuf,
    },
    PreviewUrl {
        url: String,
        default_folder: PathBuf,
    },
    AddFromPreview {
        torrent_bytes: Bytes,
        output_folder: PathBuf,
        only_files: Option<Vec<usize>>,
        paused: bool,
        seen_peers: Option<Vec<SocketAddr>>,
    },
    QuickAddUrl {
        url: String,
        output_folder: PathBuf,
        paused: bool,
    },
    Pause(usize),
    Resume(usize),
    PauseAll,
    ResumeAll,
    Delete {
        id: usize,
        delete_files: bool,
    },
    UpdateOnlyFiles {
        id: usize,
        only_files: HashSet<usize>,
    },
    SelectTorrent(Option<usize>),
    UpdateLimits {
        download_kib: u32,
        upload_kib: u32,
    },
    Shutdown,
}

pub struct EngineHandle {
    snapshot: Arc<RwLock<EngineSnapshot>>,
    cmd_tx: tokio_mpsc::UnboundedSender<EngineCommand>,
    event_rx: mpsc::Receiver<EngineEvent>,
    worker: Option<thread::JoinHandle<()>>,
}

impl EngineHandle {
    pub fn start(settings: AppSettings, egui_ctx: egui::Context) -> Self {
        let snapshot = Arc::new(RwLock::new(EngineSnapshot::default()));
        let (cmd_tx, cmd_rx) = tokio_mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::channel();

        let snap_clone = Arc::clone(&snapshot);
        let worker = thread::Builder::new()
            .name("torrent-engine".to_owned())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .worker_threads(4)
                    .build()
                {
                    Ok(rt) => rt,
                    Err(err) => {
                        if let Ok(mut s) = snap_clone.write() {
                            s.init_error = Some(format!("Failed to start Tokio runtime: {err}"));
                        }
                        egui_ctx.request_repaint();
                        return;
                    }
                };
                rt.block_on(run_engine(settings, snap_clone, cmd_rx, event_tx, egui_ctx));
            })
            .expect("spawn torrent engine thread");

        Self {
            snapshot,
            cmd_tx,
            event_rx,
            worker: Some(worker),
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        self.snapshot
            .read()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    pub fn send(&self, cmd: EngineCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn drain_events(&self) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            events.push(ev);
        }
        events
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(EngineCommand::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for EngineHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn build_session_options(settings: &AppSettings, listen_port: Option<u16>) -> SessionOptions {
    let session_dir = session_data_dir();
    let listen = listen_port.map(|port| ListenerOptions {
        mode: ListenerMode::TcpOnly,
        listen_addr: SocketAddr::from(([0, 0, 0, 0], port)),
        enable_upnp_port_forwarding: settings.enable_upnp,
        ipv4_only: false,
        ..Default::default()
    });

    let mut opts = SessionOptions {
        dht: if settings.enable_dht {
            Some(DhtSessionConfig::default())
        } else {
            None
        },
        fastresume: true,
        persistence: Some(SessionPersistenceConfig::Json {
            folder: Some(session_dir),
        }),
        listen,
        client_name_and_version: Some(concat!("RustTorrent ", env!("CARGO_PKG_VERSION")).to_owned()),
        ..Default::default()
    };

    opts.ratelimits.download_bps = NonZeroU32::new(settings.download_limit_kib.saturating_mul(1024));
    opts.ratelimits.upload_bps = NonZeroU32::new(settings.upload_limit_kib.saturating_mul(1024));
    opts
}

async fn init_session(
    settings: &AppSettings,
    event_tx: &mpsc::Sender<EngineEvent>,
) -> anyhow::Result<Arc<Session>> {
    if let Err(err) = std::fs::create_dir_all(&settings.download_dir) {
        warn!("Could not create download directory: {err}");
    }

    let primary_opts = build_session_options(settings, Some(settings.listen_port));
    match Session::new_with_opts(settings.download_dir.clone(), primary_opts).await {
        Ok(session) => Ok(session),
        Err(first_err) => {
            warn!(
                "Failed to initialize session on port {}: {first_err:#}. Retrying on automatic port.",
                settings.listen_port
            );
            let _ = event_tx.send(EngineEvent::Error(format!(
                "Port {} unavailable, switched to automatic port",
                settings.listen_port
            )));
            let fallback_opts = build_session_options(settings, Some(0));
            match Session::new_with_opts(settings.download_dir.clone(), fallback_opts).await {
                Ok(session) => Ok(session),
                Err(second_err) => {
                    warn!("Fallback listener failed: {second_err:#}. Starting without listener.");
                    let no_listen_opts = build_session_options(settings, None);
                    Session::new_with_opts(settings.download_dir.clone(), no_listen_opts).await
                }
            }
        }
    }
}

async fn run_engine(
    settings: AppSettings,
    snapshot: Arc<RwLock<EngineSnapshot>>,
    mut cmd_rx: tokio_mpsc::UnboundedReceiver<EngineCommand>,
    event_tx: mpsc::Sender<EngineEvent>,
    egui_ctx: egui::Context,
) {
    let session = match init_session(&settings, &event_tx).await {
        Ok(s) => s,
        Err(err) => {
            error!("Failed to initialize BitTorrent session: {err:#}");
            if let Ok(mut snap) = snapshot.write() {
                snap.init_error = Some(format!("{err:#}"));
            }
            egui_ctx.request_repaint();
            return;
        }
    };

    let api = Api::new(session.clone(), None);
    let mut selected_id: Option<usize> = None;

    if let Ok(mut snap) = snapshot.write() {
        snap.ready = true;
    }
    refresh_snapshot(&session, &api, selected_id, &snapshot);
    egui_ctx.request_repaint();

    let mut ticker = tokio::time::interval(Duration::from_millis(500));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = ticker.tick() => {
                refresh_snapshot(&session, &api, selected_id, &snapshot);
                egui_ctx.request_repaint();
            }
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    break;
                };
                match cmd {
                    EngineCommand::Shutdown => {
                        info!("Shutting down BitTorrent session");
                        session.cancellation_token().cancel();
                        break;
                    }
                    EngineCommand::SelectTorrent(id) => {
                        selected_id = id;
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::UpdateLimits { download_kib, upload_kib } => {
                        session.ratelimits.set_download_bps(NonZeroU32::new(download_kib.saturating_mul(1024)));
                        session.ratelimits.set_upload_bps(NonZeroU32::new(upload_kib.saturating_mul(1024)));
                    }
                    EngineCommand::PreviewBytes { bytes, default_folder } => {
                        let sess = session.clone();
                        let tx = event_tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            preview_add(sess, AddTorrent::from_bytes(bytes), default_folder, tx, ctx).await;
                        });
                    }
                    EngineCommand::PreviewUrl { url, default_folder } => {
                        let sess = session.clone();
                        let tx = event_tx.clone();
                        let ctx = egui_ctx.clone();
                        tokio::spawn(async move {
                            preview_add(sess, AddTorrent::from_url(url), default_folder, tx, ctx).await;
                        });
                    }
                    EngineCommand::AddFromPreview {
                        torrent_bytes,
                        output_folder,
                        only_files,
                        paused,
                        seen_peers,
                    } => {
                        let sess = session.clone();
                        let tx = event_tx.clone();
                        let ctx = egui_ctx.clone();
                        let snap = snapshot.clone();
                        let api_clone = api.clone();
                        let sel = selected_id;
                        tokio::spawn(async move {
                            let add = AddTorrent::from_bytes(torrent_bytes);
                            let opts = AddTorrentOptions {
                                paused,
                                only_files,
                                overwrite: true,
                                output_folder: Some(output_folder.to_string_lossy().into_owned()),
                                initial_peers: seen_peers.filter(|p| !p.is_empty()),
                                ..Default::default()
                            };
                            match sess.add_torrent(add, Some(opts)).await {
                                Ok(AddTorrentResponse::Added(_, handle)) => {
                                    let name = handle.name().unwrap_or_else(|| handle.info_hash().as_string());
                                    let _ = tx.send(EngineEvent::Info(format!("Added: {name}")));
                                }
                                Ok(AddTorrentResponse::AlreadyManaged(_, handle)) => {
                                    let name = handle.name().unwrap_or_else(|| handle.info_hash().as_string());
                                    let _ = tx.send(EngineEvent::Info(format!("Already in list: {name}")));
                                }
                                Ok(AddTorrentResponse::ListOnly(_)) => {}
                                Err(err) => {
                                    let _ = tx.send(EngineEvent::Error(format!("{err:#}")));
                                }
                            }
                            refresh_snapshot(&sess, &api_clone, sel, &snap);
                            ctx.request_repaint();
                        });
                    }
                    EngineCommand::QuickAddUrl { url, output_folder, paused } => {
                        let sess = session.clone();
                        let tx = event_tx.clone();
                        let ctx = egui_ctx.clone();
                        let snap = snapshot.clone();
                        let api_clone = api.clone();
                        let sel = selected_id;
                        tokio::spawn(async move {
                            let opts = AddTorrentOptions {
                                paused,
                                overwrite: true,
                                output_folder: Some(output_folder.to_string_lossy().into_owned()),
                                ..Default::default()
                            };
                            match sess.add_torrent(AddTorrent::from_url(url), Some(opts)).await {
                                Ok(AddTorrentResponse::Added(_, handle)) => {
                                    let name = handle.name().unwrap_or_else(|| handle.info_hash().as_string());
                                    let _ = tx.send(EngineEvent::Info(format!("Added: {name}")));
                                }
                                Ok(AddTorrentResponse::AlreadyManaged(_, handle)) => {
                                    let name = handle.name().unwrap_or_else(|| handle.info_hash().as_string());
                                    let _ = tx.send(EngineEvent::Info(format!("Already in list: {name}")));
                                }
                                Ok(AddTorrentResponse::ListOnly(_)) => {}
                                Err(err) => {
                                    let _ = tx.send(EngineEvent::Error(format!("{err:#}")));
                                }
                            }
                            refresh_snapshot(&sess, &api_clone, sel, &snap);
                            ctx.request_repaint();
                        });
                    }
                    EngineCommand::Pause(id) => {
                        if let Some(handle) = session.get(id.into())
                            && let Err(err) = session.pause(&handle).await
                        {
                            let _ = event_tx.send(EngineEvent::Error(format!("{err:#}")));
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::Resume(id) => {
                        if let Some(handle) = session.get(id.into())
                            && let Err(err) = session.unpause(&handle).await
                        {
                            let _ = event_tx.send(EngineEvent::Error(format!("{err:#}")));
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::PauseAll => {
                        let handles: Vec<_> = session.with_torrents(|iter| {
                            iter.map(|(_, h)| h.clone()).collect()
                        });
                        for handle in handles {
                            let _ = session.pause(&handle).await;
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::ResumeAll => {
                        let handles: Vec<_> = session.with_torrents(|iter| {
                            iter.map(|(_, h)| h.clone()).collect()
                        });
                        for handle in handles {
                            let _ = session.unpause(&handle).await;
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::Delete { id, delete_files } => {
                        if let Err(err) = session.delete(id.into(), delete_files).await {
                            let _ = event_tx.send(EngineEvent::Error(format!("{err:#}")));
                        } else if selected_id == Some(id) {
                            selected_id = None;
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                    EngineCommand::UpdateOnlyFiles { id, only_files } => {
                        if let Some(handle) = session.get(id.into()) {
                            if let Err(err) = session.update_only_files(&handle, &only_files).await {
                                let _ = event_tx.send(EngineEvent::Error(format!("{err:#}")));
                            } else {
                                let _ = event_tx.send(EngineEvent::Info("Updated file selection".to_owned()));
                            }
                        }
                        refresh_snapshot(&session, &api, selected_id, &snapshot);
                        egui_ctx.request_repaint();
                    }
                }
            }
        }
    }
}

async fn preview_add(
    session: Arc<Session>,
    add: AddTorrent<'_>,
    default_folder: PathBuf,
    event_tx: mpsc::Sender<EngineEvent>,
    egui_ctx: egui::Context,
) {
    let opts = AddTorrentOptions {
        list_only: true,
        output_folder: Some(default_folder.to_string_lossy().into_owned()),
        ..Default::default()
    };

    match session.add_torrent(add, Some(opts)).await {
        Ok(AddTorrentResponse::ListOnly(ListOnlyResponse {
            info_hash,
            info,
            only_files,
            output_folder,
            seen_peers,
            torrent_bytes,
        })) => {
            let name = info
                .name()
                .map(|n| n.into_owned())
                .unwrap_or_else(|| info_hash.as_string());

            let files = info
                .iter_file_details()
                .enumerate()
                .map(|(idx, f)| {
                    let included = only_files
                        .as_ref()
                        .map(|list| list.contains(&idx))
                        .unwrap_or(true);
                    PreviewFile {
                        index: idx,
                        name: f.filename.to_string(),
                        length: f.len,
                        included,
                    }
                })
                .collect();

            let preview = TorrentPreview {
                name,
                info_hash: info_hash.as_string(),
                default_folder: output_folder,
                files,
                torrent_bytes,
                seen_peers,
            };
            let _ = event_tx.send(EngineEvent::PreviewReady(preview));
        }
        Ok(AddTorrentResponse::AlreadyManaged(_, handle)) => {
            let name = handle
                .name()
                .unwrap_or_else(|| handle.info_hash().as_string());
            let _ = event_tx.send(EngineEvent::Info(format!("Already in list: {name}")));
        }
        Ok(AddTorrentResponse::Added(_, _)) => {}
        Err(err) => {
            let _ = event_tx.send(EngineEvent::PreviewError(format!("{err:#}")));
        }
    }
    egui_ctx.request_repaint();
}

fn map_status(state: TorrentStatsState, finished: bool) -> TorrentStatusKind {
    match state {
        TorrentStatsState::Initializing { paused } => {
            if paused {
                TorrentStatusKind::Paused
            } else {
                TorrentStatusKind::Initializing
            }
        }
        TorrentStatsState::Live => {
            if finished {
                TorrentStatusKind::Seeding
            } else {
                TorrentStatusKind::Downloading
            }
        }
        TorrentStatsState::Paused => TorrentStatusKind::Paused,
        TorrentStatsState::Error => TorrentStatusKind::Error,
    }
}

fn extract_eta_seconds(stats: &librqbit::TorrentStats) -> Option<u64> {
    let live = stats.live.as_ref()?;
    let remaining_bytes = stats.total_bytes.saturating_sub(stats.progress_bytes);
    if remaining_bytes == 0 {
        return None;
    }
    let bytes_per_sec = live.download_speed.as_bytes();
    if bytes_per_sec == 0 {
        return None;
    }
    Some(remaining_bytes / bytes_per_sec)
}

fn refresh_snapshot(
    session: &Session,
    api: &Api,
    selected_id: Option<usize>,
    snapshot: &RwLock<EngineSnapshot>,
) {
    let list = api.api_torrent_list_ext(ApiTorrentListOpts { with_stats: true });
    let sess_stats = api.api_session_stats();

    let mut torrents = Vec::with_capacity(list.torrents.len());
    for item in list.torrents {
        let Some(id) = item.id else {
            continue;
        };
        let stats = match item.stats {
            Some(s) => s,
            None => continue,
        };
        let name = item.name.unwrap_or_else(|| item.info_hash.clone());
        let status = map_status(stats.state, stats.finished);
        let (down_speed_mbps, up_speed_mbps, live_peers, seen_peers) = match &stats.live {
            Some(live) => (
                live.download_speed.mbps,
                live.upload_speed.mbps,
                live.snapshot.peer_stats.live,
                live.snapshot.peer_stats.seen,
            ),
            None => (0.0, 0.0, 0, 0),
        };
        let eta_seconds = extract_eta_seconds(&stats);

        torrents.push(TorrentSummary {
            id,
            info_hash: item.info_hash,
            name,
            output_folder: PathBuf::from(item.output_folder),
            status,
            progress_bytes: stats.progress_bytes,
            total_bytes: stats.total_bytes,
            uploaded_bytes: stats.uploaded_bytes,
            finished: stats.finished,
            down_speed_mbps,
            up_speed_mbps,
            eta_seconds,
            live_peers,
            seen_peers,
            total_pieces: item.total_pieces,
            error: stats.error,
        });
    }

    torrents.sort_by_key(|t| t.id);

    let selected_detail = selected_id.and_then(|id| {
        let summary = torrents.iter().find(|t| t.id == id)?.clone();
        let details = api.api_torrent_details(id.into()).ok();
        let live_stats = api.api_stats_v1(id.into()).ok();

        let (live_seeders, connecting_peers) = live_stats
            .as_ref()
            .and_then(|s| s.live.as_ref())
            .map(|l| (l.snapshot.peer_stats.live_seeders, l.snapshot.peer_stats.connecting))
            .unwrap_or((0, 0));

        let files = details
            .and_then(|d| d.files)
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(idx, f)| {
                let progress_bytes = live_stats
                    .as_ref()
                    .and_then(|s| s.file_progress.get(idx).copied())
                    .unwrap_or(0);
                FileEntrySnapshot {
                    index: idx,
                    name: f.name,
                    length: f.length,
                    progress_bytes,
                    included: f.included,
                }
            })
            .collect();

        let mut peers: Vec<PeerSnapshot> = api
            .api_peer_stats(id.into(), Default::default())
            .map(|snap| {
                snap.peers
                    .into_iter()
                    .map(|(addr, p)| PeerSnapshot {
                        addr,
                        client: p.client_name.unwrap_or_else(|| "-".to_owned()),
                        proto: p
                            .conn_kind
                            .map(|k| k.to_string().to_uppercase())
                            .unwrap_or_else(|| "-".to_owned()),
                        state: p.state.to_owned(),
                        fetched_bytes: p.counters.fetched_bytes,
                        uploaded_bytes: p.counters.uploaded_bytes,
                    })
                    .collect()
            })
            .unwrap_or_default();
        peers.sort_by(|a, b| b.fetched_bytes.cmp(&a.fetched_bytes).then_with(|| a.addr.cmp(&b.addr)));

        Some(TorrentDetailSnapshot {
            id: summary.id,
            info_hash: summary.info_hash,
            name: summary.name,
            output_folder: summary.output_folder,
            status: summary.status,
            progress_bytes: summary.progress_bytes,
            total_bytes: summary.total_bytes,
            uploaded_bytes: summary.uploaded_bytes,
            down_speed_mbps: summary.down_speed_mbps,
            up_speed_mbps: summary.up_speed_mbps,
            eta_seconds: summary.eta_seconds,
            total_pieces: summary.total_pieces,
            live_peers: summary.live_peers,
            live_seeders,
            connecting_peers,
            seen_peers: summary.seen_peers,
            error: summary.error,
            files,
            peers,
        })
    });

    let overview = SessionOverview {
        down_speed_mbps: sess_stats.download_speed.mbps,
        up_speed_mbps: sess_stats.upload_speed.mbps,
        live_peers: sess_stats.peers.live,
        uptime_seconds: sess_stats.uptime_seconds,
        dht_enabled: session.get_dht().is_some(),
    };

    if let Ok(mut snap) = snapshot.write() {
        snap.overview = overview;
        snap.torrents = torrents;
        snap.selected_detail = selected_detail;
    }
}
