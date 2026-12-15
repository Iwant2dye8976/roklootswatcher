# RoK Loot Watcher

[English](README.md) | [Tiếng Việt](README.vi.md)

Lấy cảm hứng từ: [rokbattles](https://github.com/rokbattles/rokbattles)

Ứng dụng Windows và công cụ dòng lệnh (CLI) hiệu năng cao theo dõi thư mục `mailcache` của Rise of Kingdoms theo thời gian thực. Ứng dụng giải mã cấu trúc nhị phân độc quyền của Lilith, tổng hợp chiến lợi phẩm PvE, sản lượng thu thập tài nguyên và số liệu giao tranh PvP vào kho dữ liệu SQLite chế độ WAL, đồng bộ lên Supabase Cloud và vận hành trong giao diện desktop Tauri v2 xây dựng bằng React 19, TypeScript và Tailwind CSS.

---

## Tính Năng Nổi Bật

### 1. Thu Thập & Giải Mã Thư Lilith Thời Gian Thực
- Giám sát thư mục `mailcache` theo thời gian thực bằng cờ chia sẻ tệp của Windows (`FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`), không khóa tệp và không ảnh hưởng game khi đang chạy.
- Giải mã các thẻ tuần tự hóa nhị phân của Lilith (`0x00` Null, `0x01` Bool, `0x02` U8, `0x03` F64, `0x04` String, `0x05` Table, `0xFF` End).
- Giải mã hàng loạt đa luồng bằng Rayon (`MAIL_DECODE_BATCH_SIZE`) kết hợp chỉ mục bỏ qua nhanh (`FastSkipIndex`) để không truy vấn SQLite lặp lại trên từng tệp đã xử lý.
- Tự động tách biệt đa tài khoản và cô lập dữ liệu theo UID (`player_<uid>`).

### 2. Kho Lưu Trữ SQLite Vault & Khử Trùng Lặp
- Cơ sở dữ liệu SQLite cục bộ (`rok_history_vault.db`) chạy ở chế độ WAL với timeout chống bận, giao dịch nguyên tử và tự động nâng cấp schema từ kho JSON cũ.
- Khử trùng lặp theo thời gian hằng số dựa trên mã định danh chiến báo và tự động sao lưu nhị phân gốc vào `mail_vault/`.
- Xuất dữ liệu CSV và JSON an toàn bằng tệp `.tmp` rồi đổi tên nguyên tử, kèm sao chép tóm tắt vào clipboard.

### 3. Chiến Báo PvP, Trao Đổi Quân & Kinh Tế Điểm Hoạt Lực (AP)
- **Thống Kê PvP**: Phân loại giao tranh dã chiến (field), rally và thủ thành (garrison); tính Kill Points (`T1=0.2`, `T2=2`, `T3=4`, `T4=10`, `T5=20`), bậc lính tiêu diệt và tỷ lệ trao đổi quân; phân giải tướng chính/phụ qua `commanders.yaml`.
- **Biểu Đồ Kinh Tế AP**: Biểu đồ kết hợp hai trục SVG theo dõi lượng AP tiêu hao hàng ngày đối chiếu với lượng tăng tốc thu về (`phút / 1.000 AP`), kèm theo dõi hoàn trả bình AP.
- **Đánh Giá Hiệu Suất Mục Tiêu**: Xếp hạng Pháo Đài Dã Man, Pháo Đài Motte and Bailey, Dã Man Kéo Đàn và thu thập tài nguyên theo khung ngày trượt múi giờ Việt Nam (UTC+7).

### 4. Lớp Phủ Trong Game (HUD Overlay)
- Lớp phủ WebView2 trong suốt, không viền bám theo cửa sổ Rise of Kingdoms đang hoạt động với tọa độ chuẩn DPI và xuyên chuột Win32 (`WS_EX_TRANSPARENT | WS_EX_LAYERED`).
- Phím tắt toàn cục `Ctrl+Shift+H` chuyển vòng các chế độ hiển thị (`Cards` → `MiniHud` → `Combined` → `Hidden`), hỗ trợ hiển thị số liệu Trao Đổi Quân và tự làm mờ khi không có tương tác.

### 5. LB Asset Studio
- Công cụ xem và đóng gói lại gói tài nguyên `.lb` của Unity (`LbStudioView`), hỗ trợ xem trước sprite/atlas, trình xem mesh 3D tương tác, chỉnh sửa material, chỉnh sửa text asset và trích xuất hàng loạt.

### 6. Đồng Bộ Đám Mây Supabase & Tự Động Cập Nhật
- Worker chạy nền theo mô hình Actor (`CloudSyncWorker`) hỗ trợ cập nhật theo lô (`resolution=merge-duplicates`), exponential backoff thông minh, hàng đợi ngoại tuyến và khôi phục dữ liệu đa thiết bị.
- Máy chủ loopback cục bộ phục vụ đăng nhập Google OAuth với xác thực CSRF state.
- Trình tự động cập nhật trong ứng dụng từ GitHub Releases (`UpdateModal`), đi kèm quy trình CI/CD tự động phát hành (`.github/workflows/release.yml`).

### 7. Giao Diện Desktop Hiện Đại & Đa Ngôn Ngữ
- Giao diện Tauri v2 + React 19 + TypeScript + Tailwind CSS với danh sách chiến báo ảo hóa mượt mà, chủ đề Sáng/Tối, Command Palette, danh mục vật phẩm nhúng sẵn (`loot.json`), song ngữ Anh/Việt, thu nhỏ xuống khay hệ thống và tự khởi động cùng Windows qua Registry.

---

## Bắt Đầu Sử Dụng

### Giao Diện Đồ Họa (GUI)
Khởi chạy `rok_watcher.exe`. Ứng dụng tự động quét các ổ đĩa thông dụng để tìm thư mục `mailcache` của Rise of Kingdoms, hoặc cho phép chọn đường dẫn tùy chỉnh trong tab **Cài đặt**.

### Giao Diện Dòng Lệnh (CLI)
Kiểm tra nhanh, phân tích và xuất dữ liệu trực tiếp từ PowerShell hoặc Command Prompt:

```powershell
# Phân tích toàn bộ mục tiêu và xuất kết quả dạng JSON
.\rok_watcher.exe --cli --mode all-targets --json

# Phân tích các trận Motte and Bailey trong 7 ngày gần nhất
.\rok_watcher.exe --cli --mode motte --days 7

# Phân tích thu thập tài nguyên trong 30 ngày gần nhất
.\rok_watcher.exe --cli --mode gathering --days 30

# Xem toàn bộ danh sách cờ lệnh hỗ trợ
.\rok_watcher.exe --help
```

---

## Hướng Dẫn Cấu Hình Đồng Bộ Đám Mây (Supabase)

Để kích hoạt sao lưu đám mây và đồng bộ giữa nhiều máy tính:

1. Tạo một dự án trên [Supabase](https://supabase.com).
2. Mở mục **SQL Editor** trong Supabase Dashboard và chạy tệp [`resources/supabase_migration_report_records.sql`](resources/supabase_migration_report_records.sql).
3. Bật **Google Provider** trong **Authentication → Providers**.
4. Trong RoK Loot Watcher, vào **Cài đặt → Đồng bộ Đám mây**, nhập Supabase URL cùng Anon Key rồi bấm **Đăng nhập Google**.

---

## Quy Trình Biên Dịch & Phát Triển

### Yêu Cầu Môi Trường
- Rust 1.77+ (phiên bản 2021)
- Node.js 18+ và npm
- Visual Studio C++ Build Tools (Windows)

### Các Lệnh Thao Tác

```powershell
# 1. Cài đặt gói phụ thuộc giao diện
npm --prefix ui install

# 2. Biên dịch giao diện React
npm --prefix ui run build

# 3. Chạy kiểm thử đơn vị và tích hợp (274 tests)
cargo test

# 4. Kiểm tra mã nguồn với Clippy
cargo clippy -- -D warnings

# 5. Biên dịch tệp thực thi tối ưu hóa
cargo build --release

# 6. Sao chép tệp thực thi ra thư mục gốc dự án
Copy-Item -Force .\target\release\rok_watcher.exe .\rok_watcher.exe
```

---

## Tổng Quan Cấu Trúc Dự Án

```text
roklootswatcher/
├── src/
│   ├── lib.rs                  # Gốc thư viện & các module tái xuất tương thích
│   ├── main.rs                 # Điểm khởi chạy, phân tích CLI, single-instance & khởi động GUI
│   ├── domain/
│   │   ├── model/              # Kiểu dữ liệu cốt lõi (ReportRecord, BattleReport, combat/config/records)
│   │   └── loot_catalog.rs     # Danh mục loot.json nhúng sẵn & phân giải rương tài nguyên
│   ├── pipeline/
│   │   ├── lilith_stream.rs    # Bộ giải mã luồng nhị phân định dạng mailcache của Lilith
│   │   ├── classifier/         # Phân loại thư, phần thưởng, tướng & trích xuất PvP
│   │   ├── watcher/            # Giám sát tệp có debounce & luồng giải mã theo lô
│   │   ├── analyzer/           # Lọc ngày UTC+7, kinh tế AP & tính toán trao đổi quân PvP
│   │   └── exporters.rs        # Bộ xuất CSV & JSON nguyên tử
│   ├── storage/
│   │   ├── vault/              # Kho SQLite WAL, FastSkipIndex, truy vấn & kiểm thử
│   │   ├── vault_migrate.rs    # Khởi tạo schema & nâng cấp kho dữ liệu cũ
│   │   └── cloud_sync/         # Worker chạy nền, Supabase REST API & loopback OAuth
│   ├── platform/
│   │   ├── overlay_tracker/    # Theo dõi tọa độ cửa sổ RoK & phím tắt Ctrl+Shift+H
│   │   ├── updater.rs          # Bộ tự cập nhật GitHub Releases & thay nóng tệp thực thi
│   │   ├── autostart.rs        # Quản lý tự khởi động cùng Windows qua Registry
│   │   └── single_instance.rs  # Windows Mutex & tín hiệu kích hoạt cửa sổ
│   ├── lb_studio/              # Bộ phân tích gói .lb Unity, trích xuất texture/mesh/material & đóng gói lại
│   └── tauri_app/              # Lệnh backend Tauri v2, DTO, lệnh LB & quản lý cửa sổ overlay
├── ui/                         # Giao diện React 19 + TypeScript + Tailwind CSS
│   └── src/
│       ├── api/                # Wrapper Tauri IPC & dữ liệu giả lập dự phòng
│       ├── store/              # Kho trạng thái trung tâm & lắng nghe sự kiện Tauri
│       ├── features/           # dashboard, battles, inventory, settings, overlay, lb-studio
│       ├── components/         # Titlebar, Sidebar, GlobalFilterBar, InspectorDrawer, UpdateModal
│       ├── utils/              # Ảnh đại diện tướng, tra cứu NPC & định dạng tài nguyên
│       └── i18n.ts             # Bản địa hóa song ngữ (EN/VI)
├── tests/                      # Bộ kiểm thử tích hợp
└── resources/                  # Schema SQL Supabase, biểu tượng, mẫu & tài nguyên tĩnh
```

---

## Giấy Phép Sử Dụng

Phục vụ nhu cầu cá nhân và cộng đồng người chơi Rise of Kingdoms. Phát hành theo các điều khoản quy định trong kho lưu trữ dự án.
