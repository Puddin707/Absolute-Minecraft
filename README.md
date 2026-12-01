# Absolute Minecraft

Một tựa game sandbox voxel độc lập, được xây dựng bằng ngôn ngữ Rust và đồ họa hiện đại `wgpu` (trên nền tảng Horizon).

## Tính năng nổi bật

- **JEI / Trình xem công thức (tích hợp native bằng Rust):**
  - Bảng danh sách & tìm kiếm toàn bộ vật phẩm ngay trong giao diện túi đồ/rương.
  - Xem công thức chế tạo (`Chuột trái` / phím `R`) và công dụng (`Chuột phải` / phím `U`) theo từng tab bàn chế tạo, lò nung, v.v., hỗ trợ chuyển tab và quay lại lịch sử tra cứu bằng `Backspace`.
- **Waystones (tích hợp native bằng Rust):**
  - Toàn bộ 10 biến thể Waystone (`Andesite`, `Mossy Andesite`, `Sandstone`, `Deepslate`, `Blackstone`, `End Stone`, `Red Nether Bricks`, `Purpur`, `Prismarine`, `Mud Bricks`), 8 màu **Sharestone**, **Portstone** (một chiều) và **Warp Plate** (cùng **Dormant / Attuned / Crumbling Shard**).
  - Hỗ trợ **Blank Scroll**, **Bound Scroll**, **Return Scroll**, **Warp Scroll**, **Portal Scroll** và **Warp Stone** (có hồi chiêu).
  - Sinh tên mặc định theo `MrPorkNameGenerator`, lưu/đồng bộ theo từng world & dimension, đổi tên bằng `Shift + Chuột phải`, và dịch chuyển ngầm trực tiếp không hiện lệnh `/tp` ra khung chat.
- **Carry On (tích hợp native bằng Rust):**
  - `Shift + Chuột phải` bằng hai tay trống để nhặt khối chức năng (Rương, Lò nung, Thùng gỗ, Phễu, Spawner, Shulker Box, v.v.) và bế các mob phù hợp, giữ nguyên dữ liệu bên trong.
  - Đầy đủ hoạt ảnh hai tay bê vác cùng mô hình 3D thật của khối/mob ở cả **góc nhìn thứ nhất (FPP)** và **góc nhìn thứ ba (TPP)**, hỗ trợ xếp chồng mob, làm chậm di chuyển theo độ nặng, khóa đổi hotbar/ném/đánh khi đang bê, và tự đặt lại khối nếu nhân vật chết khi tắt `keepInventory`.
- **AppleSkin (tích hợp native bằng Rust):**
  - Hiển thị thanh tiến trình tiêu hao thể lực (`Exhaustion`) phía sau thanh đói, viền vàng độ no bão hòa (`Saturation`), và nhấp nháy xem trước lượng đùi gà/bão hòa/máu ước tính sẽ hồi khi cầm thức ăn trên tay.
  - Hiển thị trực quan biểu tượng đùi gà & giọt bão hòa ngay trong tooltip của thức ăn (tự nhận diện món gây hiệu ứng xấu/ôi).
- **Enchantment Descriptions (tích hợp native bằng Rust):**
  - Tự động hiển thị mô tả công dụng ngay dưới từng dòng phù phép trên Sách phù phép và trang bị.
  - Hỗ trợ đầy đủ 43 phù phép vanilla 26.3 cho cả **Tiếng Việt** và **Tiếng Anh**, đồng thời tự nhận thêm khóa `.desc`/`.description` từ resource pack hoặc mod bên ngoài.
- **Hỗ trợ Android APK & Điều khiển cảm ứng (Starling Touch Controls):**
  - Build APK `arm64-v8a` tự động qua GitHub Actions ([`.github/workflows/android.yml`](.github/workflows/android.yml)) và phát hành trực tiếp tại mục **Releases** (`Android Latest` / tag `v*`).
  - Vào thẳng game sau khi chuẩn bị xong dữ liệu (không qua launcher ngoài).
  - Tích hợp trình chỉnh sửa bố cục nút cảm ứng (**Layout Editor**), thêm/tùy chỉnh nút bấm riêng và lưu cấu hình vào `touch-layout.json`.
  - Đóng gói sẵn các content mod tích hợp (`waystones`, `alexsmobs`) trong `assets/builtin-mods.zip`.

## Cách chơi ngay

- **Windows:** Nhấp đúp vào `Play-AbsoluteMinecraft.bat` hoặc chạy trực tiếp `AbsoluteMinecraft.exe` trong thư mục game (nếu có bản build sẵn).
- **Android (`arm64-v8a`):** Tải file `.apk` tại mục **Releases** trên GitHub và cài trực tiếp lên thiết bị.

## Cách biên dịch (dành cho phát triển)

1. Chuẩn bị tài nguyên vanilla vào `.local/` theo hướng dẫn của Horizon (`horizon-prepare`).
2. Biên dịch bản tối ưu trên desktop:

```sh
cargo build --profile fast -p horizon-game
```

3. File chạy được tạo tại `target/fast/absolute-minecraft.exe` (có thể copy ra `AbsoluteMinecraft.exe` ở thư mục gốc để chạy).
4. Trên Android, workflow GitHub Actions sẽ tự build `libhorizon_android.so` qua `cargo-ndk` và đóng gói bằng `packaging/android/build_apk.py`.
