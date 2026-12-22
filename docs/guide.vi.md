# Hướng dẫn dùng Upstroke

[English](guide.md)

- [Cài đặt](#cài-đặt)
- [Chọn và chỉnh tiếng](#chọn-và-chỉnh-tiếng)
- [Nhập gói tiếng](#nhập-gói-tiếng)
- [Tự làm gói tiếng](#tự-làm-gói-tiếng)
- [Câu hỏi thường gặp](#câu-hỏi-thường-gặp)

## Cài đặt

Cần macOS 12 trở lên, chip Apple hoặc Intel.

1. Tải file `.dmg` ở trang [Releases](https://github.com/duchuynguyen93/upstroke/releases), mở ra rồi kéo Upstroke vào Applications.
2. Mở Upstroke. macOS sẽ chặn vì app chưa được Apple xác nhận. Vào **System Settings > Privacy & Security**, kéo xuống và bấm **Open Anyway**.
3. Trong Upstroke, bấm **Cho phép…** rồi bật Upstroke trong danh sách **Input Monitoring**.
4. Gõ thử. Nếu chưa có tiếng, thoát hẳn Upstroke rồi mở lại.

Đóng cửa sổ thì app vẫn chạy trên thanh menu. Bấm biểu tượng ở đó để bật tắt tiếng, đổi kiểu tiếng, mở lại cửa sổ hoặc thoát.

## Chọn và chỉnh tiếng

Bấm một tiếng ở cột trái để nghe và dùng luôn.

| Nhóm | Là gì | Chỉnh được |
|---|---|---|
| Thu âm thật | Thu từ bàn phím thật | Thẻ Chỉnh âm |
| Tổng hợp | App tự tạo ra | Thẻ Switch, Bàn phím và Chỉnh âm |
| Gói đã nhập | Gói bạn thêm vào | Thẻ Chỉnh âm |
| Tiếng của tôi | Bản bạn đã chỉnh và lưu | Như tiếng gốc |

Bấm đúp vào một thanh trượt để đưa nó về mức ban đầu. **Đặt lại** trả cả tiếng về như cũ. **Lưu thành…** cất bản đã chỉnh vào nhóm Tiếng của tôi.

### Nghe thử và so sánh

- **Nghe thử:** app tự gõ câu mẫu liên tục. Trong lúc đó bạn cứ đổi tiếng hoặc kéo thanh chỉnh để nghe khác biệt. Bạn gõ phím thì nó tự dừng, 2 giây sau chạy tiếp.
- **So sánh:** tiếng đang dùng thành A, rồi chọn B ở cột trái. App phát luân phiên từng câu; tắt **Luân phiên** để tự bấm chuyển A hoặc B. Bấm dấu × để kết thúc và giữ tiếng đang nghe.

### Loa laptop thiếu trầm?

Kéo **Đầm cho loa laptop** trong thẻ Chỉnh âm. Thử 50% trước. Nếu nghe rè thì giảm Âm trầm hoặc âm lượng.

### Vài công thức

| Muốn | Làm |
|---|---|
| Trầm, đầm | Chọn *Thock trầm*. Cao độ −3, Âm trầm +9, Âm giữa −2, Âm cao −8 |
| Đầm hết cỡ | Như trên nhưng Cao độ −6, Âm trầm +12, Âm giữa −4, Âm cao −10, Độ ngân 60% |
| Đầm nhanh, một thanh | Đầm cho loa laptop 60–100% |
| Đỡ chói | Giảm Âm cao |
| Khô, gọn | Giảm Độ ngân và Vang phòng |
| Chỉ kêu khi nhấn | Kéo Tiếng nhả phím về 0 |

## Nhập gói tiếng

Upstroke đọc được gói của [Mechvibes](https://mechvibes.com), app tiếng phím cơ mã nguồn mở có nhiều gói do cộng đồng làm.

1. Tải một gói ở [thư viện Mechvibes](https://mechvibes.com/sound-packs).
2. Nếu là file ZIP thì **giải nén** trước.
3. Trong Upstroke, bấm **Nhập gói tiếng…** ở cuối cột trái.
4. Chọn **thư mục** chứa file `config.json`.

Upstroke chép gói vào chỗ riêng, nên sau đó bạn có thể xoá thư mục đã tải. Phím nào gói không có tiếng thì mượn tiếng của phím khác.

## Tự làm gói tiếng

### Cách dễ: chỉ cần xếp file

```
Phím của tôi/
  press/        tiếng nhấn (bắt buộc)
    1.wav
    2.wav
    3.wav
    SPACE.wav
    ENTER.wav
  release/      tiếng nhả (không bắt buộc)
    1.wav
    SPACE.wav
```

- Nhận WAV, MP3, OGG, FLAC. Mỗi file là một tiếng, tối đa 2 giây.
- Các tên riêng: `SPACE`, `ENTER`, `BACKSPACE`, `TAB`, `SHIFT`, `CAPS`. File tên khác được dùng thay phiên cho những phím còn lại, nên có từ 3 file trở lên thì nghe tự nhiên hơn.
- Phải có ít nhất một file không mang tên riêng trong `press/`.
- Không để file `config.json` trong thư mục này.
- Tên thư mục là tên gói.

### Cách chi tiết: mỗi phím một tiếng

Dùng [trình tạo gói của Mechvibes](https://editor.mechvibes.com), hoặc tự viết `config.json`:

```json
{
  "name": "Phím của tôi",
  "audio_file": "sound.ogg",
  "definitions": {
    "KeyA":  { "timing": [[1200, 1310], [1310, 1400]] },
    "Space": { "timing": [[5000, 5180], [5180, 5300]] }
  }
}
```

Trong `timing`, cặp đầu là lúc bắt đầu và kết thúc của tiếng nhấn, cặp sau là của tiếng nhả, tính bằng mili giây trong file âm thanh. Upstroke cũng đọc được gói Mechvibes đời cũ.

Muốn chia sẻ gói cho người khác thì hãy dùng tiếng bạn tự thu hoặc được phép dùng.

## Câu hỏi thường gặp

### App có ghi lại những gì tôi gõ không?

Không. App chỉ cần mã phím để chọn tiếng và làm sáng phím trên hình. Nó không lưu, không ghi nhật ký và không gửi gì đi; trong app không có phần kết nối mạng. Mã nguồn công khai để bạn kiểm tra.

### Vì sao macOS báo không mở được app, hoặc nhắc tới phần mềm độc hại?

Vì app chưa được Apple xác nhận (việc này cần tài khoản nhà phát triển trả phí). Chỉ mở nếu bạn tải từ trang Releases ở trên và tin nguồn này. Làm theo bước 2 của phần [Cài đặt](#cài-đặt).

### Đã cấp quyền mà vẫn im?

Thử lần lượt:

1. Công tắc góc trên bên phải đang ở **Đang bật**.
2. Thoát hẳn Upstroke từ thanh menu rồi mở lại.
3. Trong Input Monitoring, xoá Upstroke khỏi danh sách rồi thêm lại. Hay gặp sau khi cập nhật, vì macOS coi bản mới là app khác.
4. Thẻ **Đầu ra**: đúng thiết bị phát, Âm lượng không ở mức 0. Kiểm tra cả âm lượng của máy.
5. Nếu bật **Im khi micro đang dùng**, app sẽ im khi có app khác dùng micro.

### Sao gõ mật khẩu lại không có tiếng?

macOS giấu phím với mọi ứng dụng khi bạn đang ở ô mật khẩu. Đó là điều nên có, và app không vượt qua được.

### Tiếng ra bị trễ?

- Tai nghe Bluetooth và AirPlay thường trễ thêm 100–250 ms. Hãy dùng loa trong máy hoặc tai nghe có dây.
- Thẻ **Đầu ra**, chọn **Tức thì · 32**.
- Với tiếng thu âm, bật **Vào tiếng ngay** trong thẻ Chỉnh âm.
- Phím đầu tiên sau khi nghỉ lâu có thể trễ hơn một chút. Muốn tránh thì đặt **Nghỉ khi không gõ** thành **Không**; đổi lại máy sẽ không tự ngủ khi app đang chạy.

### Tiếng bị rè hoặc đứt quãng?

Chọn **Cân bằng · 128** trong thẻ Đầu ra. Nếu đã tăng Âm trầm hoặc Đầm cho loa laptop nhiều thì giảm bớt.

### Người họp cùng có nghe thấy không?

Micro có thể thu tiếng từ loa. Bật **Im khi micro đang dùng** hoặc đeo tai nghe.

### Vì sao không chỉnh được Switch và Bàn phím?

Bạn đang dùng tiếng thu sẵn, nên loại switch đã cố định. Chọn một tiếng trong nhóm Tổng hợp để chỉnh hai thẻ này.

### Nhập gói báo lỗi?

- Chọn đúng thư mục chứa `config.json`. Nhiều gói sau khi giải nén có thêm một lớp thư mục bên ngoài.
- Chưa giải nén: app chưa đọc được file ZIP.
- Nếu tự làm gói, xem lại phần [Tự làm gói tiếng](#tự-làm-gói-tiếng).

### Xoá gói đã nhập thế nào?

Bản hiện tại chưa có nút xoá gói. Tiếng trong nhóm Tiếng của tôi thì đổi tên và xoá được.

### Có bản Windows hay Linux không?

Chưa. Phần lõi viết để chạy được trên nhiều hệ điều hành, nhưng hiện mới có bản macOS.

### Gỡ app thế nào?

1. Tắt **Mở khi đăng nhập** nếu đang bật, rồi thoát app.
2. Xoá Upstroke trong Applications.
3. Muốn xoá cả cài đặt và gói đã nhập: xoá thư mục `~/Library/Application Support/Upstroke`.
4. Bỏ Upstroke khỏi danh sách Input Monitoring.

Vẫn chưa được? [Mở một issue](https://github.com/duchuynguyen93/upstroke/issues) và ghi rõ phiên bản macOS, loại máy, thiết bị phát.
