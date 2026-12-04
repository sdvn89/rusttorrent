pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    const TIB: f64 = GIB * 1024.0;

    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < MIB {
        format!("{:.1} KiB", b / KIB)
    } else if b < GIB {
        format!("{:.2} MiB", b / MIB)
    } else if b < TIB {
        format!("{:.2} GiB", b / GIB)
    } else {
        format!("{:.2} TiB", b / TIB)
    }
}

pub fn format_speed_mbps(mbps: f64) -> String {
    if !mbps.is_finite() || mbps <= 0.0 {
        return "0 B/s".to_owned();
    }
    let bytes_per_sec = mbps * 1024.0 * 1024.0;
    if bytes_per_sec < 1.0 {
        return "0 B/s".to_owned();
    }
    if bytes_per_sec < 1024.0 {
        format!("{bytes_per_sec:.0} B/s")
    } else if bytes_per_sec < 1024.0 * 1024.0 {
        format!("{:.1} KiB/s", bytes_per_sec / 1024.0)
    } else if bytes_per_sec < 1024.0 * 1024.0 * 1024.0 {
        format!("{mbps:.2} MiB/s")
    } else {
        format!("{:.2} GiB/s", mbps / 1024.0)
    }
}

pub fn format_duration(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let secs = seconds % 60;

    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {secs}s")
    } else {
        format!("{secs}s")
    }
}

pub fn format_ratio(downloaded: u64, uploaded: u64) -> String {
    if downloaded == 0 {
        "0.00".to_owned()
    } else {
        format!("{:.2}", uploaded as f64 / downloaded as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(1024 * 1024), "1.00 MiB");
        assert_eq!(format_bytes(5 * 1024 * 1024 * 1024), "5.00 GiB");
        assert_eq!(format_bytes(2 * 1024 * 1024 * 1024 * 1024), "2.00 TiB");
    }

    #[test]
    fn test_format_speed_mbps() {
        assert_eq!(format_speed_mbps(0.0), "0 B/s");
        assert_eq!(format_speed_mbps(-1.0), "0 B/s");
        assert_eq!(format_speed_mbps(0.5), "512.0 KiB/s");
        assert_eq!(format_speed_mbps(2.5), "2.50 MiB/s");
        assert_eq!(format_speed_mbps(1536.0), "1.50 GiB/s");
    }

    #[test]
    fn test_format_duration() {
        assert_eq!(format_duration(9), "9s");
        assert_eq!(format_duration(125), "2m 5s");
        assert_eq!(format_duration(7500), "2h 5m");
        assert_eq!(format_duration(90_000), "1d 1h");
    }

    #[test]
    fn test_format_ratio() {
        assert_eq!(format_ratio(0, 1024), "0.00");
        assert_eq!(format_ratio(1000, 1500), "1.50");
    }
}
