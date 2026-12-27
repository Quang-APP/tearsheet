# Hướng dẫn Tearsheet

Tên Tearsheet chỉ là tên tạm, đổi lúc nào cũng được.

## Cài app

Giải nén `tearsheet-…-linux-x86_64-full.tar.gz`, mở terminal trong thư mục đó, chạy:

```sh
./install.sh
```

App hiện trong menu ứng dụng. Các bản sau không cần tải lại phần tìm kiếm, nên chỉ cần gói nhỏ không có chữ `full`. Gỡ: `./install.sh --remove`, ảnh của bạn vẫn còn nguyên.

Đổi sang tiếng Việt: bánh răng ở góc trên bên phải, mục **Language**.

## Nối với Chrome, chỉ một lần

1. Trong app bấm bánh răng, rồi **Nối với Chrome**. App chép sẵn mọi thứ và hiện ba bước.
2. Trong Chrome mở `chrome://extensions`, bật **Developer mode** ở góc trên bên phải.
3. Bấm **Load unpacked**. Trong cửa sổ chọn thư mục, nhấn `Ctrl+L`, dán đường dẫn mà app đã chép, nhấn Enter, rồi mở.
4. Ghim nút Tearsheet lên thanh công cụ nếu thích: hình mảnh ghép, rồi cái ghim.

Khi app báo **Chrome đã nối được với app** là xong. Tab nào đang mở sẵn vẫn dùng được, không cần tải lại.

Có bản mới thì bấm nút tải lại của Tearsheet trong `chrome://extensions`.

## Lưu

- **Rê chuột lên ảnh rồi nhấn `Alt+S`.** Không cần mở app. Ảnh được lưu ở cỡ lớn nhất mà trang có, kèm tên tác giả và link tới trang gốc.
- **Trên YouTube**, `Alt+S` lưu đúng khung hình đang hiện, kèm link tới đúng giây đó. Muốn khung nét thì chọn độ phân giải cao trước.
- **Bấm nút Tearsheet trên thanh công cụ** để tự chọn một ảnh, hoặc kéo một vùng trên trang.
- Chuột phải lên ảnh cũng có mục lưu.
- Không qua Chrome: kéo file hay cả thư mục vào cửa sổ app, dán ảnh bằng `Ctrl+V`, hoặc bấm **+** rồi **Chụp một vùng màn hình**.

Lưu nhầm thì bấm **Hoàn tác** ngay trên thẻ vừa hiện.

## Tìm

- **Gõ mô tả:** `tay cầm kiếm`, `con mèo đang ngủ`, `lâu đài trong sương`. Tiếng Anh cũng được. Gõ có dấu thì đúng hơn. Tên tác giả và tên trang cũng tìm được.
- **Theo màu:** bấm hình bảng màu trong ô tìm. Gõ thêm mô tả để tìm cả hai.
- **Theo ảnh giống:** chuột phải lên ảnh, **Tìm ảnh giống**.

Tiếng Việt được dịch bằng một danh sách từ có sẵn trong app. Từ nào app chưa biết thì nó nói rõ, lúc đó thử từ khác hoặc gõ tiếng Anh.

## Bảng ảnh

Giữ `Ctrl` rồi bấm nhiều ảnh, bấm **Cho vào bảng**. Hoặc kéo ảnh thả lên một bảng ở trên cùng.

Trong bảng: kéo để dời, kéo góc để phóng to, cuộn để lại gần, giữ `Space` rồi kéo để dời cả bảng.

| Phím | Việc |
| --- | --- |
| `F` | Lật ngang |
| `G` | Đen trắng, để nhìn sáng tối |
| `D` | Lưới 3, 4, 8 ô |
| `I` | Lấy màu |
| `T` | Xếp gọn lại |
| `0` | Xem hết |
| `Ctrl+Z` | Hoàn tác |

## Tập vẽ theo giờ

Bấm hình đồng hồ ở góc trên, chọn 30 giây tới 10 phút cho mỗi ảnh, rồi **Bắt đầu**. App lần lượt đưa ảnh ngẫu nhiên, vòng tròn ở dưới cạn dần là hết giờ và sang ảnh sau.

Ảnh lấy từ chỗ bạn đang đứng: đang tìm `bàn tay` thì chỉ tập bàn tay, đang chọn vài ảnh thì chỉ các ảnh đó, đang mở bảng thì lấy trong bảng. `Phím cách` tạm dừng, mũi tên để đổi ảnh, `F` lật, `G` đen trắng, `D` lưới, `Esc` kết thúc.

## Mang sang Smock

Mở bảng, bấm **Mở trong Smock**. Bảng nằm cạnh chỗ vẽ, không bao giờ bị xuất theo tranh. Bấm vào ảnh trong đó là lấy màu ngay. Sửa bảng bên Tearsheet thì bên Smock đổi theo. File Smock tự nhớ bảng của nó. Cần Smock 0.2.0 trở lên.

## Ảnh nằm ở đâu

Trong `Pictures/Tearsheet` (thư mục Ảnh của bạn), chia theo tháng, là file ảnh bình thường. Bỏ app đi thì ảnh vẫn còn đó. Ảnh đã xóa được giữ 30 ngày trong thư mục ẩn `.tearsheet/removed`. Mọi thứ chạy trên máy bạn, không gửi gì đi đâu.

## Mã nguồn và GitHub

Giải nén `tearsheet-…-source.zip` vào chỗ bạn muốn giữ lâu dài, rồi:

```sh
./up.sh
```

Lần đầu nó hỏi tên repo và tạo repo riêng tư. Lần sau có bản mới, tải file `tearsheet-….bundle` về rồi chạy lại `./up.sh`: nó tự gộp, giữ chỗ bạn đã sửa, rồi đẩy lên.
