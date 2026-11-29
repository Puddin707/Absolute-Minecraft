# Absolute Minecraft

Một tựa game sandbox voxel độc lập, được xây dựng bằng ngôn ngữ Rust và đồ họa hiện đại `wgpu` (trên nền tảng Horizon).

## Tính năng nổi bật

- **Waystones (tích hợp native bằng Rust):**
  - Toàn bộ 10 biến thể Waystone (`Andesite`, `Mossy Andesite`, `Sandstone`, `Deepslate`, `Blackstone`, `End Stone`, `Red Nether Bricks`, `Purpur`, `Prismarine`, `Mud Bricks`), 8 màu **Sharestone**, **Portstone** (một chiều) và **Warp Plate** (cùng **Dormant / Attuned / Crumbling Shard**).
  - Hỗ trợ **Blank Scroll**, **Bound Scroll**, **Return Scroll**, **Warp Scroll**, **Portal Scroll** và **Warp Stone** (có hồi chiêu).
  - Sinh tên mặc định theo `MrPorkNameGenerator`, lưu/đồng bộ theo từng world & dimension, đổi tên bằng `Shift + Chuột phải`, và dịch chuyển ngầm trực tiếp không hiện lệnh `/tp` ra khung chat.
- **Carry On (tích hợp native bằng Rust):**
  - `Shift + Chuột phải` bằng hai tay trống để nhặt khối chức năng (Rương, Lò nung, Thùng gỗ, Phễu, Spawner, Shulker Box, v.v.) và bế các mob phù hợp, giữ nguyên dữ liệu bên trong.
  - Đầy đủ hoạt ảnh hai tay bê vác cùng mô hình 3D thật của khối/mob ở cả **góc nhìn thứ nhất (FPP)** và **góc nhìn thứ ba (TPP)**, hỗ trợ xếp chồng mob, làm chậm di chuyển theo độ nặng, khóa đổi hotbar/ném/đánh khi đang bê, và tự đặt lại khối nếu nhân vật chết khi tắt `keepInventory`.

## Cách chơi ngay

- Nhấp đúp vào `Play-AbsoluteMinecraft.bat` hoặc chạy trực tiếp `AbsoluteMinecraft.exe` trong thư mục game (nếu có bản build sẵn).

## Cách biên dịch (dành cho phát triển)

1. Chuẩn bị tài nguyên vanilla vào `.local/` theo hướng dẫn của Horizon (`horizon-prepare`).
2. Biên dịch bản tối ưu:

```sh
cargo build --profile fast -p horizon-game
```

3. File chạy được tạo tại `target/fast/absolute-minecraft.exe` (có thể copy ra `AbsoluteMinecraft.exe` ở thư mục gốc để chạy).
