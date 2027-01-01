<p align="center">
  <img src="assets/logo.png" alt="Iruka" width="112">
</p>

<h1 align="center">Iruka</h1>

<p align="center">
  App xem YouTube cho Linux, Windows và Android.
</p>

<p align="center">
  <a href="https://github.com/SmolSame/iruka/releases/latest"><b>Tải về</b></a> ·
  <a href="README.md">English</a> ·
  <a href="https://github.com/SmolSame/iruka/issues">Báo lỗi</a>
</p>

<p align="center">
  <img src="docs/screenshots/watch.png" alt="Xem MV trong Iruka" width="820">
</p>

Iruka (イルカ, *cá heo*) là bản fork của [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) với giao diện
riêng. Video chạy qua [mpv](https://mpv.io), bên trong không có trình duyệt nào. Bạn đăng nhập tài khoản YouTube hay không đều
xem được, và không có quảng cáo.

Tới giờ app chủ yếu chạy trên một cái laptop Linux. Windows và Android dùng được nhưng chắc còn nhiều lỗi hơn, bạn gặp
thì [báo ở đây](https://github.com/SmolSame/iruka/issues) giúp nhé.

## Tải về

Mọi file nằm ở trang [bản mới nhất](https://github.com/SmolSame/iruka/releases/latest).

| Máy | File | Cách cài |
| --- | --- | --- |
| Windows 10/11 (64-bit) | `Iruka-…-setup.exe` | Mở lên là cài, không cần quyền quản trị |
| Windows, không cài | `Iruka-…-windows-x64.zip` | Giải nén hết ra rồi mở `iruka.exe` |
| Linux bất kỳ (x86_64) | `Iruka-…-x86_64.AppImage` | `chmod +x` rồi chạy |
| Debian, Ubuntu, Mint | `iruka_…_amd64.deb` | `sudo apt install ./iruka_*_amd64.deb` |
| Fedora, openSUSE | `iruka-….x86_64.rpm` | `sudo dnf install ./iruka-*.x86_64.rpm` |
| Arch và máy khác | `Iruka-…-linux-x86_64.tar.gz` | Cài `mpv`, giải nén, chạy `./install.sh` |
| Android 8.0 trở lên | `Iruka-Android-….apk` | Mở trên điện thoại rồi cho phép cài |

Windows có thể báo "nhà phát hành không xác định" vì bộ cài chưa có chữ ký. Chọn *Thông tin thêm → Vẫn chạy*, hoặc
[kiểm tra file](README.md#checking-a-download) trước.

Nếu máy tính có sẵn Stream Tube, lần đầu mở Iruka sẽ chép lịch sử, kênh đăng ký và đăng nhập của nó sang, còn Stream Tube
vẫn giữ nguyên. Trên Android thì xuất bản sao lưu đầy đủ ở Stream Tube rồi khôi phục trong Iruka.

## Trông thế nào

<p align="center">
  <img src="docs/screenshots/night.png" alt="Một MV trong theme Deep sea, ánh cam của nó hắt ra trang" width="49%">
  <img src="docs/screenshots/search.png" alt="Trang tìm kiếm trong theme Deep sea" width="49%">
</p>

Nút điều khiển nằm dưới video nên không che hình, còn thanh tua là một vệt nước, gợn sóng khi video đang chạy. Màu ở rìa video
hắt ra trang xung quanh. Trên máy tính, ánh đó còn lấp luôn chỗ viền đen ở chế độ rạp và toàn màn hình, và cả trang quanh video
Shorts.

Có 14 theme màu, thêm sáng và tối thường, hoặc bạn tự làm: chọn ba màu, phần còn lại Iruka tính, xong lưu thành tệp gửi bạn bè
được. Màu nhấn, font, góc bo và kính đều chỉnh được, trên Linux còn theo được màu của
[Caelestia](https://github.com/caelestia-dots). Máy nóng hay chậm thì vào *Cài đặt → Hiệu năng*, bấm một cái là giảm hiệu ứng.

<p align="center">
  <img src="docs/screenshots/look.png" alt="Trang Giao diện trong cài đặt" width="700">
</p>

## Làm được gì

- Tìm kiếm, Shorts, danh sách phát, bình luận, chương, phụ đề
- Xem live kèm chat. Live đã xong thì chat chạy lại theo video
- Tới 4K, tốc độ 0,25× tới 4×, chỉ nghe tiếng, cửa sổ nổi, nhiều tab
- Xem chung: tạo phòng, đưa bạn bè mã 6 số, ai cũng xem cùng một giây
- Chuông báo video mới, có một danh sách để chỉnh từng kênh: báo hết, báo một phần hoặc không báo
- Dịch phụ đề khi video không có tiếng bạn cần (qua Google Dịch)
- `Ctrl+K` để tìm mọi lệnh, trang, cài đặt hay theme
- `Ctrl+E` để kéo các nút dưới video và thanh bên tới chỗ bạn muốn, cất bớt, ghim kênh
- Hẹn giờ tắt, tiếng nhỏ dần rồi mới dừng
- Tự bỏ qua đoạn tài trợ bằng [SponsorBlock](https://sponsor.ajay.app). Có sẵn [DeArrow](https://dearrow.ajay.app) và
  [Return YouTube Dislike](https://returnyoutubedislike.com)
- Tải video, tiếng, phụ đề. Trên 360p thì cần yt-dlp và FFmpeg, Iruka sẽ hỏi để tải giúp
- Ẩn Shorts, bình luận, video đã xem hoặc cả một kênh
- Chặn từ khoá theo chủ đề: chặn "kpop" thì phần lớn video BLACKPINK cũng mất. Bạn xem được danh sách tên nó tìm ra và bỏ
  những tên sai
- Nhập từ YouTube Takeout, NewPipe, FreeTube, OPML, Stream Tube, và xuất ra lại được hết
- Proxy, ẩn danh, mang theo USB, tự mở cùng máy
- 16 thứ tiếng trên máy tính. Android có tiếng Anh, tiếng Việt và một phần tiếng Nga

<p align="center">
  <img src="docs/screenshots/arrange.png" alt="Sắp lại các nút dưới video bằng Ctrl+E" width="700">
</p>

<p align="center">
  <img src="docs/screenshots/together.png" alt="Hai người xem chung một phòng" width="700">
</p>

Trong phòng, Iruka của mỗi người tự phát video, không ai phải chia sẻ màn hình nên hình nét theo mạng của bạn. Ai dừng, tua hay
đổi video thì cả phòng theo, trừ khi chủ phòng tắt chuyện đó đi. Chủ phòng cho từng người vào, mỗi phòng tối đa 25 người. Tính năng
này còn mới, chưa ai thử giữa hai nhà khác nhau, có gì trục trặc thì báo giúp nhé. Trong phòng chưa có chat, nên bạn cứ gọi điện
kèm theo.

Điện thoại và máy tính vào chung một phòng được.

Trên máy tính, Iruka dùng được luôn phiên đăng nhập YouTube có sẵn trong Firefox, Floorp, Zen hoặc LibreWolf. Với Chrome, Edge
hoặc Brave, nó mở một cửa sổ cho bạn đăng nhập, xong thì cửa sổ tự đóng. Khi đó trang chủ, các tab trên đó và cột gợi ý giống hệt
trên youtube.com. Bạn chưa bấm nút thì nó không đụng gì tới trình duyệt.

Trên Linux, Iruka còn mở được link YouTube bạn bấm trong app khác (*Cài đặt → Chung*). Link ngay trong trình duyệt thì cần một
[userscript](userscript/iruka.user.js) nhỏ, dùng cho cả Linux lẫn Windows, trang cài đặt đó có chỉ từng bước. Chrome và Edge thì phải
bật thêm *Allow user scripts* cho Violentmonkey.

Nếu bạn nghe nhạc bằng [Fuka](https://github.com/SmolSame/fuka-music), mở video thì nhạc tự dừng, và ngược lại.

## Android

<p align="center">
  <img src="docs/screenshots/android-watch.png" alt="Xem video trên Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-search.png" alt="Tìm kiếm trên Android" width="230">
  &nbsp;
  <img src="docs/screenshots/android-settings.png" alt="Trang Giao diện trên Android" width="230">
</p>

Bản điện thoại trông y như trên máy tính, thêm phát nền, cửa sổ nổi, cử chỉ và tải về. Kính chỉ bẻ cong được hình phía sau từ
Android 13 trở lên, máy cũ hơn thì kính trong suốt bình thường.

## Lỗi đã biết

- YouTube đôi khi báo *"Đăng nhập để xác nhận bạn không phải là bot"*. Đăng nhập hoặc cập nhật yt-dlp thường là hết.
- Trên Ubuntu 22.04 không có card đồ hoạ, cửa sổ bị đen. Máy 22.04 có card thì chưa thử. Debian 13, Fedora và Ubuntu 24.04
  thì chạy được.
- Phòng xem chung không chạy được qua proxy, và mạng ở trường hay công ty có thể chặn nó.
- Chưa có bản macOS.

## Riêng tư

Iruka không thu thập gì và không có máy chủ riêng. Nó nói chuyện với YouTube, với GitHub để xem có bản mới không (tắt thông báo
được), và với SponsorBlock, DeArrow, Return YouTube Dislike khi bạn bật chúng. Nếu bạn cho dịch phụ đề
thì lời phụ đề được gửi tới Google Dịch. Đăng nhập nằm trong máy bạn, chỉ gửi tới YouTube và Google.

Lúc bạn ở trong phòng xem chung, máy của mọi người nối thẳng với nhau, nên người trong phòng thấy được địa chỉ IP, tên và video đang
phát của nhau. Các máy tìm nhau qua máy chủ công cộng của [iroh](https://www.iroh.computer), nơi này cũng chuyển hộ dữ liệu (đã mã
hoá) khi hai mạng không nối thẳng được. Chỉ đưa mã cho bạn bè thôi nhé. Không ở trong phòng thì mấy thứ này không chạy.

Bấm `?` trong app để xem và đổi phím tắt. Cách tự build và cách kiểm tra file tải về nằm trong [README tiếng Anh](README.md).

## Nguồn và giấy phép

Phần lớn mã nguồn đến từ [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) của
[Avaneesh Inamdar](https://github.com/Avaneesh-Inamdar) và những người cùng làm. Mã nguồn theo [giấy phép MIT](LICENSE), còn file
Android, Windows và AppImage có kèm thư viện GPL (NewPipe Extractor, mpv, FFmpeg).

Iruka không liên quan tới YouTube hay Google. Xem YouTube ngoài app chính thức, không quảng cáo, hoặc tải video về có thể trái
[điều khoản của YouTube](https://www.youtube.com/t/terms), bạn tự chịu trách nhiệm khi dùng. Nếu được thì ủng hộ những người làm
video bạn xem.

Video trong ảnh là của người làm ra chúng: *Way 2 U* của [Ouro Kronii](https://www.youtube.com/@OuroKronii), *THIS IS MYTH* của
[hololive English](https://www.youtube.com/@hololiveEnglish) và *Stellar Stellar* của [Hoshimachi Suisei](https://www.youtube.com/@HoshimachiSuisei).
Họ không liên quan gì tới Iruka.
