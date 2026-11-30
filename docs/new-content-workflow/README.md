# New Content Workflow (Quy trình thêm Content mới vào Horizon)

Thư mục này tập hợp các tài liệu hướng dẫn chuẩn để thêm **content thật (`first-class native`)** vào Horizon — không làm kiểu addon chắp vá — đồng thời tối ưu tối đa **thời gian build, dung lượng ổ đĩa và quota**.

> **Nguyên tắc sống:** Mỗi lần thêm hệ thống content mới (mob, boss, block chức năng, item đặc biệt, UI/sách, dimension, cơ chế mod lớn...), cập nhật lại doc tương ứng hoặc tạo thêm doc mới ngay trong `docs/new-content-workflow/` để các lần sau mở ra làm thẳng, không phải đọc dò lại từ đầu.

## Mục lục Workflow hiện có

| Tài liệu | Nội dung |
|---|---|
| [native-mobs-citadel.md](native-mobs-citadel.md) | Checklist từng file để port mob chuẩn 100% từ Java/Citadel thành `Species` gốc trong Horizon (`GrizzlyBear`, `Roadrunner`, `Crow`...) |
| [fast-build-and-disk.md](fast-build-and-disk.md) | Quy trình build nhanh dùng chung `target\fast`, giữ nguyên `target\fast\`, tránh sinh `target\debug`, deploy ra `AbsoluteMinecraft.exe` & dọn dung lượng |
| [added-content/](added-content/README.md) | **Danh mục toàn bộ Content đã thêm vào game** (Mob, Đồ/Item & Effect, Block & Tính năng) kèm bảng **kết hợp chéo giữa các content** |

## Nguyên tắc làm việc mặc định

1. **Port chuẩn gốc Java (`1:1`) từ source thật & trung thực %**: Luôn clone hoặc đối chiếu trực tiếp từ source Java đúng phiên bản (tạm ở `.local/<mod>-java`). Thiếu phần nào trong engine Horizon thì mở rộng trực tiếp `horizon-client` / `horizon-items` / `horizon-world` (bao gồm cả đồng bộ LAN/Singleplayer `lan/mod.rs`, `remote_mob_data.rs`, `remote/tick.rs` và `entity_nbt.rs`) thay vì mượn tạm template không khớp. Phần nào chưa port xong 100% phải ghi rõ còn thiếu gì và ước lượng `%`.
2. **Code + Fast Build -> Người dùng tự test trong game**: Không tự bật game chạy test ngầm (`horizon-ctl` / test harness nặng) trừ khi được yêu cầu rõ. Làm xong là check biên dịch (`cargo check --profile fast`), build `target\fast\absolute-minecraft.exe` rồi copy ra `AbsoluteMinecraft.exe`.
3. **Sửa đâu đi thẳng đó**: Tra trước bảng file ở các doc trong thư mục này thay vì quét tìm lại toàn repo.
4. **Kết hợp chéo giữa các Content với nhau (Cross-Content Synergy)**: Mỗi khi thêm content mới (mob, item, block, tính năng...), **bắt buộc kiểm tra xem có thể kết hợp với các content đã có trong [added-content/](added-content/README.md) hay không** — nếu có thì code tích hợp luôn (VD: Mob mới bế được qua `Carry On`, tra công thức qua `JEI`, tra sách `Animal Dictionary`, tương tác với Mob/Block khác...) và ghi rõ vào doc tương ứng!
5. **Cập nhật Doc liên tục**: Mỗi lần thêm content mới xong, cập nhật lại các file trong `added-content/` (và thêm doc workflow mới nếu phát sinh hệ thống/cơ chế mới).
