<p align="center">
  <img src="assets/logo.png" alt="Iruka" width="112">
</p>

<h1 align="center">Iruka</h1>

<p align="center">
  App xem YouTube nhẹ cho Linux, Windows và Android.<br>
  Không cần trình duyệt, không quảng cáo, không theo dõi.
</p>

<p align="center">
  <a href="https://github.com/SmolSame/iruka/releases/latest"><b>Tải về</b></a> ·
  <a href="README.md">English</a> ·
  <a href="https://github.com/SmolSame/iruka/issues">Báo lỗi</a>
</p>

<p align="center">
  <img src="docs/screenshots/watch.png" alt="Xem phim trong Iruka" width="780">
</p>

Iruka (イルカ, *cá heo*) là một app riêng để xem YouTube. Giao diện vẽ bằng card đồ hoạ, phim chạy thẳng qua
[mpv](https://mpv.io), nên không có trình duyệt nào chạy ngầm bên dưới. Iruka phát triển từ
[Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop) của Avaneesh Inamdar và giữ đủ
tính năng của app đó.

> Iruka còn mới. Tới giờ nó chủ yếu chạy trên một máy Linux, còn Windows và Android được thử ít hơn nhiều. Gặp lỗi thì [báo ở đây](https://github.com/SmolSame/iruka/issues) giúp nhé.

## Tải về

Lấy file ở [bản mới nhất](https://github.com/SmolSame/iruka/releases/latest); chỗ `…` là số phiên bản.

| Máy | File | Cách cài |
| --- | --- | --- |
| **Windows 10/11** (64-bit) | `Iruka-…-setup.exe` | Mở lên là cài, không cần quyền quản trị |
| Windows, không cài | `Iruka-…-windows-x64.zip` | Giải nén hết ra rồi mở `iruka.exe` |
| **Linux bất kỳ** (x86_64) | `Iruka-…-x86_64.AppImage` | `chmod +x` rồi chạy, không cần cài thêm gì |
| Debian, Ubuntu, Mint | `iruka_…_amd64.deb` | `sudo apt install ./iruka_*_amd64.deb` |
| Fedora, openSUSE | `iruka-….x86_64.rpm` | `sudo dnf install ./iruka-*.x86_64.rpm` |
| Arch và máy khác | `Iruka-…-linux-x86_64.tar.gz` | Cài `mpv`, giải nén, chạy `./install.sh` |
| **Android 8.0 trở lên** | `Iruka-Android-….apk` | Mở trên điện thoại, cho phép cài từ app đang dùng |

- **Windows có thể báo "nhà phát hành không xác định"**, vì bộ cài chưa có chữ ký trả phí. Chọn
  *Thông tin thêm → Vẫn chạy*. Muốn chắc file đúng là của repo này thì [kiểm tra trước](README.md#checking-a-download).
- Tải video trên 360p cần yt-dlp và FFmpeg. Lần đầu cần tới, Iruka sẽ hỏi để tải giúp.
- Nếu máy có sẵn Stream Tube, Iruka chép một bản lịch sử, kênh đăng ký và đăng nhập của nó để dùng tiếp.
  Stream Tube vẫn giữ nguyên.

## Có gì khác

**Thanh tua bằng nước.** Phần đã xem gợn sóng khi phim chạy và lặng xuống khi dừng. Tua, dừng hay chỉnh âm lượng
đều có giọt nước đáp lại. Nút điều khiển nằm dưới phim, không che hình.

**Mọi thứ chuyển động.** Phim bay qua lại giữa trang xem, chế độ rạp, toàn màn hình và khung nhỏ. Trang và tab
trượt vào từ đúng phía của nó. Muốn ít lại hoặc tắt hẳn đều được.

**Nhiều kiểu giao diện.** 14 theme sáng và tối, màu nhấn và font tuỳ chọn, góc bo tuỳ chỉnh. Liquid glass
chỉnh được độ mờ, độ cong, cầu vồng, và ánh sáng từ rìa phim loang ra trang, có trên cả Linux, Windows và
Android. Trên Linux còn lấy được màu theo [Caelestia](https://github.com/caelestia-dots).

<p align="center">
  <img src="docs/screenshots/look.png" alt="Chọn giao diện" width="780">
</p>

**Nhẹ máy.** *Cài đặt → Hiệu năng* có ba mức, từ bật hết tới nhẹ nhất. Trên Linux với chip đồ hoạ AMD hoặc Intel, hình
đã giải mã đi thẳng ra màn hình, không chép qua RAM.

**Trang chủ của chính bạn.** Khi đăng nhập, các tab ở trang chủ là tab YouTube làm cho tài khoản của bạn. Trên máy tính,
Iruka còn dùng được phiên đăng nhập YouTube có sẵn trong Firefox, Floorp, Zen hoặc LibreWolf. Khi đó trang chủ và
cột video gợi ý là đúng những gì youtube.com chọn cho bạn. Chưa bấm nút thì nó
không đụng gì tới trình duyệt.

**Link YouTube mở thẳng ở đây.** Trên Linux, bật *Cài đặt → Chung → Mở link YouTube bằng Iruka*: link bấm trong app chat
hay terminal sẽ mở bằng Iruka, link khác vẫn mở bằng trình duyệt. Link ngay trong trình duyệt thì dùng
[userscript](userscript/iruka.user.js) nhỏ, cài từ cùng trang đó theo ba bước, trên cả Windows lẫn Linux. Chrome và Edge
bắt phải bật thêm *Allow user scripts* cho Violentmonkey thì script mới chạy; bước 3 cho biết đã được chưa.

**Nhường tiếng với [Fuka](https://github.com/SmolSame/fuka-music)**, app nghe nhạc: mở video thì nhạc dừng, và ngược lại.

## Làm được gì

- **Không quảng cáo**, và tự bỏ qua đoạn tài trợ bằng [SponsorBlock](https://sponsor.ajay.app). Có sẵn
  [DeArrow](https://dearrow.ajay.app) và [Return YouTube Dislike](https://returnyoutubedislike.com)
- **Có tài khoản hay không đều dùng được.** Kênh đăng ký, lịch sử, danh sách phát lưu ngay trên máy; đăng nhập thì là của tài khoản
- Tìm kiếm, Shorts, phát trực tiếp kèm chat, danh sách phát, kênh, bình luận, chương, phụ đề chỉnh kiểu được
- Tới 4K, tốc độ 0,25× tới 4×, chỉ nghe tiếng, cửa sổ nổi, nhiều tab
- Tải video, tải tiếng, tải phụ đề
- Ẩn Shorts, bình luận, video đã xem, kênh không muốn thấy
- Chặn cả chủ đề, không chỉ từ khoá: chặn "kpop" thì BLACKPINK cũng biến mất. Iruka tra từ khoá trên YouTube,
  không dùng tài khoản của bạn, rồi liệt kê các tên tìm được để bạn bỏ tên sai. Nó không bắt được hết mọi video
- Nhập từ YouTube Takeout, NewPipe, FreeTube, OPML, Stream Tube; xuất ra được hết
- Proxy, ẩn danh, chế độ mang theo USB, tự mở cùng máy
- Tiếng Việt, English và 14 thứ tiếng khác

**Trên Android**, app trông như bản máy tính: kính lỏng, nền nước, thanh tua mặt nước, ánh sáng quanh video, cùng các theme và ba mức
hiệu năng. Có phát nền, cửa sổ nổi, cử chỉ và tải về. Kính bẻ cong được những gì phía sau từ Android 13 trở lên; máy cũ hơn thì
kính chỉ trong suốt bình thường. Menu có tiếng Anh và tiếng Việt, tiếng Nga thì mới một phần.

**Có gì mới.** Cả ba bản đều báo khi có bản mới, và cập nhật xong thì kể cho bạn những gì vừa thay đổi. Hai thứ này nằm trong
*Cài đặt → Giới thiệu*, không thích thì tắt thông báo ở đó.

## Nên biết

- YouTube đôi khi báo *"Đăng nhập để xác nhận bạn không phải là bot"*. Đăng nhập trong app hoặc cập nhật yt-dlp thường là hết.
- Gói Linux đã thử trên Debian 13, Fedora và Ubuntu 24.04. Trên Ubuntu 22.04 không có card đồ hoạ thì cửa sổ bị đen;
  máy 22.04 có card thì chưa thử.
- Chưa có bản macOS.
- Iruka không thu thập gì và không có máy chủ riêng. Đăng nhập nằm trong máy bạn, chỉ gửi tới YouTube và Google.
- Iruka là dự án độc lập, không liên quan tới YouTube hay Google. Xem YouTube ngoài app chính thức, không quảng cáo, hoặc tải
  video về có thể trái [điều khoản của YouTube](https://www.youtube.com/t/terms); bạn tự chịu trách nhiệm khi dùng. Nếu được thì
  ủng hộ những người làm video bạn xem.

Phím tắt, cách tự build và cách kiểm tra file tải về nằm trong [README tiếng Anh](README.md).

## Cảm ơn

[Avaneesh Inamdar](https://github.com/Avaneesh-Inamdar) và mọi người đã làm [Stream Tube](https://github.com/Avaneesh-Inamdar/Stream-Tube-Desktop):
phần lớn mã của Iruka đến từ đó. Mã nguồn theo [giấy phép MIT](LICENSE); file Android, Windows và AppImage có kèm thư viện GPL (NewPipe Extractor, mpv, FFmpeg).
Phim trong ảnh là [Big Buck Bunny](https://peach.blender.org) và các phim mở khác của [Blender Studio](https://studio.blender.org), CC BY.
