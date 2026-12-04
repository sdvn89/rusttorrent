# RustTorrent

Ứng dụng BitTorrent desktop nhẹ, chạy native trên Windows, viết bằng **Rust** (`eframe` / `egui` + `librqbit`).

Lightweight native Windows BitTorrent desktop client written in **Rust** (`eframe` / `egui` + `librqbit`).

---

## Tính năng chính / Key Features

- **Thêm torrent dễ dàng / Flexible Torrent Adding**:
  - Mở file `.torrent`, kéo-thả trực tiếp vào cửa sổ, hoặc thêm qua **Magnet link / URL / Info Hash**.
  - Hộp thoại xem trước danh sách file để chọn tệp cần tải và thư mục lưu trước khi bắt đầu.
- **Quản lý tải & seed / Download & Seeding Management**:
  - Tạm dừng / tiếp tục từng torrent hoặc tất cả, xóa khỏi danh sách hoặc xóa kèm dữ liệu trên đĩa.
  - Theo dõi tốc độ tải xuống/tải lên, tiến độ, ETA, tỷ lệ chia sẻ (Ratio), chi tiết từng file và danh sách Peers (`TCP` / `uTP`).
  - Cho phép thay đổi danh sách file cần tải ngay cả sau khi đã thêm torrent.
- **Giao thức đầy đủ / Full Protocol Support**:
  - Hỗ trợ DHT, tracker HTTP/HTTPS/UDP, LSD (Local Service Discovery), UPnP port forwarding, và Fastresume/lưu phiên tự động.
- **Nhẹ & Song ngữ / Lightweight & Bilingual**:
  - Đóng gói thành 1 file `.exe` duy nhất, giao diện hỗ trợ **Tiếng Việt (`VI`)** và **English (`EN`)**, chế độ **Tối / Sáng (Dark / Light)**.
  - Giới hạn tốc độ tải xuống/tải lên trực tiếp trong phần Cài đặt.

---

## Build & Run

Yêu cầu / Requirements: Rust toolchain (`rustc` + `cargo`) trên Windows (`x86_64-pc-windows-msvc`).

```powershell
# Chạy bản debug / Run in debug mode
cargo run

# Chạy unit tests / Run unit tests
cargo test

# Build bản phát hành nhẹ / Build optimized release binary
cargo build --release
```

File thực thi sau khi build release nằm tại:
Release executable output path:

`target\release\rust-torrent.exe`
