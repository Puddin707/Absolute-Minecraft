# Workflow: Build Nhanh, Tiết Kiệm Quota & Quản Lý Dung Lượng

> **QUY TẮC BẮT BUỘC: LUÔN GIỮ LẠI `target\fast\` (~12–13 GB).**
> `target\fast\` là cache biên dịch của `--profile fast` để xuất ra `AbsoluteMinecraft.exe`. Tuyệt đối không xóa `target\fast\` khi dọn dẹp để giữ tốc độ build tăng dần (incremental) ~2 phút thay vì phải build lại từ đầu.

## 1. Tại sao `target/` hay phình 25–30 GB?

Cargo tạo **1 thư mục cache riêng cho mỗi profile**:
- `target\fast\` (~12.33 GB): **GIỮ LẠI** — cache cho `--profile fast` dùng build `AbsoluteMinecraft.exe`.
- `target\debug\` (16–25+ GB): Cache phụ sinh ra mỗi khi chạy `cargo check` / `cargo test` mặc định — có thể xóa bất cứ lúc nào.

## 2. Lệnh chuẩn khi làm việc (chỉ giữ 1 cache `target\fast`)

1. **Kiểm tra lỗi biên dịch khi đang sửa code** (không tạo `target\debug`):
   ```sh
   cargo check --profile fast -p horizon-client
   ```
2. **Build game khi sửa xong**:
   ```sh
   cargo build --profile fast -p horizon-game
   ```
   *(Lưu ý: Không thêm `--bin horizon-ctl` chung lệnh với `-p horizon-game` nếu muốn build lại `absolute-minecraft.exe`.)*
3. **Cập nhật file chạy (deploy)** — kiểm tra không có tiến trình game cũ đang chạy, kiểm tra `LastWriteTime` mới rồi copy:
   ```powershell
   Copy-Item -Force "target\fast\absolute-minecraft.exe" "AbsoluteMinecraft.exe"
   ```
4. **Không tự chạy test game (`horizon-ctl` / `--tests`)** nếu không có yêu cầu: người dùng sẽ mở [AbsoluteMinecraft.exe](../../AbsoluteMinecraft.exe) test trực tiếp.

## 3. Dọn ổ đĩa an toàn (khi gần đầy)

- **An toàn xóa ngay** (không làm chậm build game chính):
  - `target\debug\` (thu hồi ngay 15–25 GB)
  - Các thư mục clone tạm trong `.local\` nếu đã port xong hẳn (VD: `.local\carryon-java`, `.local\waystones-java`) — **giữ lại `.local\alexsmobs-java`** nếu đang port tiếp các đợt Alex's Mobs sau để khỏi clone lại.
  - `%TEMP%\hz-*` và thư mục `scratch\`
- **TUYỆT ĐỐI GIỮ LẠI (KHÔNG ĐƯỢC XÓA)**:
  - **`target\fast\`** (~12.33 GB — cache `--profile fast` để build nhanh `AbsoluteMinecraft.exe`; xóa là mất toàn bộ cache build nhanh).
  - `.local\horizon-client\26.3` và `.local\minecraft\` (dữ liệu tài nguyên để chạy game).
