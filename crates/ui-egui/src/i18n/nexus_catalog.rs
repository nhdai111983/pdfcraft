//! NexusOffice: Vietnamese that Nexus PDF shows where craft-i18n's Vietnamese catalog has none,
//! or words it differently on purpose.
//!
//! Upstream moved every interface catalog to craft-i18n (`CRAFT_I18N_DIR`, at the commit in
//! `craft-i18n.rev`) and deleted the in-repo `i18n/*.tsv` files, including the `vi.tsv` the Nexus
//! branches had edited. The Nexus rows live here instead, one overlay over the Vietnamese catalog:
//! [`super::tr`] (and so `tl!`, [`super::tr_ctx`] without a context row of its own, menu labels
//! without an `@id` row) looks a key up here first when the interface is in Vietnamese, then in
//! craft-i18n. Keys are the English source strings, exactly as the code passes them; `{name}`
//! placeholders stay as they are. A row that craft-i18n's Vietnamese catalog gains with the same
//! wording can be removed from here.

use std::collections::HashMap;
use std::sync::LazyLock;

/// (English key, Vietnamese).
const ROWS: &[(&str, &str)] = &[
    // The standard stamps, placed with these words (`Shape::Stamp::text`).
    ("APPROVED", "ĐÃ DUYỆT"),
    ("COMPLETED", "HOÀN THÀNH"),
    ("CONFIDENTIAL", "MẬT"),
    ("DRAFT", "BẢN NHÁP"),
    ("FINAL", "BẢN CUỐI"),
    ("FOR COMMENT", "XIN Ý KIẾN"),
    ("FOR PUBLIC RELEASE", "ĐƯỢC CÔNG BỐ"),
    ("INFORMATION ONLY", "ĐỂ THAM KHẢO"),
    ("NOT APPROVED", "KHÔNG DUYỆT"),
    ("NOT FOR PUBLIC RELEASE", "KHÔNG CÔNG BỐ"),
    ("PRELIMINARY RESULTS", "KẾT QUẢ SƠ BỘ"),
    ("VOID", "HỦY BỎ"),
    ("ACCEPTED", "CHẤP NHẬN"),
    ("INITIAL HERE", "KÝ NHÁY TẠI ĐÂY"),
    ("REJECTED", "TỪ CHỐI"),
    ("SIGN HERE", "KÝ TẠI ĐÂY"),
    ("WITNESS", "NGƯỜI LÀM CHỨNG"),
    ("RECEIVED", "ĐÃ NHẬN"),
    ("REVIEWED", "ĐÃ XEM XÉT"),
    ("REVISED", "ĐÃ SỬA ĐỔI"),
    // "Chứng thư số" is what Vietnamese law and the certificate providers call a digital ID.
    ("Choose a digital ID.", "Chọn một chứng thư số."),
    ("Choose the digital ID that you want to use for signing:", "Chọn chứng thư số mà bạn muốn dùng để ký:"),
    ("Configure a Digital ID for Signing", "Cấu hình chứng thư số để ký"),
    ("Configure New Digital ID", "Cấu hình chứng thư số mới"),
    (
        "Create a new Digital ID (self-signed, saved to a password-protected file)",
        "Tạo chứng thư số mới (tự ký, lưu vào tệp được bảo vệ bằng mật khẩu)",
    ),
    ("Digital ID", "Chứng thư số"),
    ("Digital ID password", "Mật khẩu chứng thư số"),
    ("No digital IDs yet.", "Chưa có chứng thư số nào."),
    ("Sign with a Digital ID", "Ký bằng chứng thư số"),
    ("The Keychain's digital IDs couldn't be listed: {e}", "Không thể liệt kê các chứng thư số của Keychain: {e}"),
    ("The Windows store's digital IDs couldn't be listed: {e}", "Không thể liệt kê các chứng thư số của kho Windows: {e}"),
    ("There is no folder to save the digital ID in.", "Không có thư mục nào để lưu chứng thư số."),
    ("Use a Digital ID from a file", "Dùng chứng thư số từ một tệp"),
    ("Use a Digital ID on a USB token", "Dùng chứng thư số trên USB Token"),
    ("Token driver", "Trình điều khiển token"),
    ("None found", "Không tìm thấy"),
    (
        "Plug the token in first. The driver comes with the token's own program; choose only a file its maker gave you, since it runs inside this app.",
        "Cắm token trước. Trình điều khiển đi kèm phần mềm của token; chỉ chọn tệp do nhà cung cấp token đưa, vì tệp đó chạy ngay trong ứng dụng này.",
    ),
    ("Add a timestamp", "Thêm dấu thời gian"),
    ("Insert pages from clipboard", "Chèn trang từ bảng tạm"),
    ("Timestamp server", "Máy chủ dấu thời gian"),
    ("Check revocation", "Kiểm tra thu hồi"),
    ("Add to trusted certificates", "Thêm vào chứng thư tin cậy"),
    ("Show certificate…", "Xem chứng thư…"),
    ("Export certificate…", "Xuất chứng thư…"),
    (
        "The signer's identity is unknown because it has not been included in your list of trusted certificates and none of its parent certificates are trusted certificates.",
        "Chưa rõ danh tính người ký: chứng thư này và chứng thư của nơi cấp đều chưa có trong danh sách tin cậy của bạn.",
    ),
    ("Asking the issuer…", "Đang hỏi nơi cấp…"),
    (
        "Asks the certificate's issuer over the internet. Only the certificate's number is sent, not the document.",
        "Hỏi nơi cấp chứng thư qua mạng xem chứng thư có bị thu hồi không. Chỉ gửi số hiệu chứng thư, không gửi tài liệu.",
    ),
    ("The certificate doesn't say where to ask.", "Chứng thư không ghi địa chỉ để hỏi."),
    (
        "The issuer's certificate wasn't found, so its answer can't be checked.",
        "Không tìm được chứng thư của nơi cấp nên không kiểm được câu trả lời.",
    ),
    ("The issuer gave no usable answer. Check the internet connection and try again.", "Nơi cấp không trả lời được. Kiểm tra mạng rồi thử lại."),
    ("The certificate has expired; its issuer may no longer keep track of it.", "Chứng thư đã hết hạn; nơi cấp có thể không còn theo dõi nữa."),
    ("The certificate's issuer says the certificate has not been revoked ({}).", "Nơi cấp cho biết chứng thư chưa bị thu hồi ({})."),
    ("The certificate's issuer says the certificate has been revoked ({}).", "Nơi cấp cho biết chứng thư đã bị thu hồi ({})."),
    (
        "The certificate's issuer says the certificate has been revoked ({}), after the trusted time of signing, so the signature stands.",
        "Nơi cấp cho biết chứng thư đã bị thu hồi ({}), nhưng sau thời điểm ký đã được xác nhận, nên chữ ký vẫn còn giá trị.",
    ),
    ("Needs the internet. Only a hash of the signature is sent, not the document.", "Cần có mạng. Chỉ gửi mã băm của chữ ký, không gửi tài liệu."),
    ("USB token  ·  ", "USB Token  ·  "),
    ("Token PIN", "Mã PIN của token"),
    ("A few wrong PINs lock the token. The PIN is not kept.", "Nhập sai mã PIN vài lần thì token bị khóa. Mã PIN không được lưu lại."),
    ("Choose the token's driver.", "Chọn trình điều khiển của token."),
    ("There is no certificate for signing on this token.", "Token này không có chứng thư nào dùng để ký."),
    ("A USB token can't be used in the browser.", "Không dùng được USB Token trong trình duyệt."),
    ("this digital ID can't be read", "không đọc được chứng thư số này"),
    // QC 2026-12-23. Redaction is "che" (to cover) everywhere, as the strip's "Tìm và che" says:
    // craft-i18n's "Xóa nội dung nhạy cảm" and "đánh dấu xóa" read as deleting.
    ("Redact", "Che nội dung"),
    ("Redact pages", "Che cả trang"),
    ("Redact a PDF", "Che nội dung trong PDF"),
    ("Find text and redact", "Tìm và đánh dấu che"),
    ("Mark for redaction", "Đánh dấu để che"),
    // The search's ready-made patterns (phone numbers, e-mail addresses, dates): craft-i18n's
    // "Họa tiết" is an ornament.
    ("Patterns", "Mẫu có sẵn"),
    // Cutting pages (to paste them) and cropping them both read "Cắt trang".
    ("Cut pages", "Cắt để dán"),
    ("Crop pages", "Xén lề trang"),
    // Nexus wording (nx `vi.tsv`, 2026-10): "Lưu thay đổi", not "Lưu các thay đổi" (the save
    // prompt reads shorter and as the other Nexus apps word it).
    ("Save changes?", "Lưu thay đổi?"),
    ("Save changes to “{name}” before closing?", "Lưu thay đổi của “{name}” trước khi đóng?"),
    // craft-i18n e45ddf7..575cfde: PdfCraft's own rows leave these in English, over common.tsv's
    // Vietnamese (the Nexus `vi.tsv` had it).
    ("Less", "Ít hơn"),
    // The refusal of every form command, not only Flatten: Import data, Tab order, Properties.
    ("This document has no form fields to flatten", "Tài liệu này không có trường biểu mẫu nào"),
    ("This document has no comments to flatten", "Tài liệu này không có nhận xét nào"),
    ("Print pages", "In trang"),
    ("Add 3D model", "Thêm mô hình 3D"),
    ("Automatically tag text", "Tự gắn thẻ cho chữ"),
    ("Convert to a static form", "Chuyển thành biểu mẫu tĩnh"),
    ("Import bookmarks", "Nhập dấu trang"),
    ("Load installed font", "Nạp phông chữ đã cài"),
    ("Prepare grouped text", "Chuẩn bị nhóm chữ"),
    ("Light Mode", "Chế độ sáng"),
    ("Dark Mode", "Chế độ tối"),
    ("Light gray", "Sáng"),
    ("Dark gray", "Tối"),
    // A user can't set an environment variable: say what they can do.
    (
        "Text recognition isn't installed: its model files are missing. Reinstall PdfCraft, or set PDFCRAFT_MODELS to the folder that holds them.",
        "Chưa có bộ nhận dạng chữ trên máy này. Hãy cài lại Nexus PDF để có đủ bộ nhận dạng.",
    ),
    ("“{command}” {when}", "“{command}” {when}"),
    // Document languages, in the text recognition window.
    ("English", "Tiếng Anh"),
    ("Vietnamese", "Tiếng Việt"),
    ("Arabic", "Tiếng Ả Rập"),
    ("Chinese (Simplified)", "Tiếng Trung (giản thể)"),
    ("Filters", "Bộ lọc"),
    ("Standard Business", "Công việc thông dụng"),
    ("Subscript", "Chỉ số dưới"),
    ("Superscript", "Chỉ số trên"),
    // Pages ▸ Change page size…, Cut white margins…
    ("Change page size…", "Đổi khổ trang…"),
    ("Change page size", "Đổi khổ trang"),
    ("Change Page Size", "Đổi khổ trang"),
    ("Cut white margins…", "Cắt lề trắng…"),
    ("Cut white margins", "Cắt lề trắng"),
    ("Cut White Margins", "Cắt lề trắng"),
    ("Page size", "Khổ trang"),
    ("Cut margins", "Cắt lề trắng"),
    ("Paper", "Khổ giấy"),
    ("Custom size", "Tự đặt kích thước"),
    ("Scale the content to fit", "Thu phóng nội dung cho vừa"),
    ("White to leave", "Chừa lại quanh chữ"),
    ("Looking at the pages…", "Đang xem các trang…"),
    ("There are no white margins to cut", "Không có lề trắng để cắt"),
    ("The document changed meanwhile; try again", "Tài liệu vừa thay đổi; hãy thử lại"),
    ("Nothing is deleted: Set Page Boxes brings the margins back.", "Không xóa gì: vào Đặt các hộp trang để lấy lại lề."),
    (
        "Wide pages get the paper turned. Comments, links and form fields move along.",
        "Trang nằm ngang thì giấy cũng xoay ngang. Nhận xét, liên kết và ô biểu mẫu dời theo.",
    ),
    ("Comments, links and form fields move along.", "Nhận xét, liên kết và ô biểu mẫu dời theo."),
    // Pages ▸ Number pages across files…
    ("Number pages across files…", "Đánh số trang qua nhiều tệp…"),
    ("Number pages across files", "Đánh số trang qua nhiều tệp"),
    ("Numbering several files needs the desktop app", "Đánh số nhiều tệp chỉ có ở bản cài trên máy tính"),
    ("Add files", "Thêm tệp"),
    ("Choose a folder for the numbered copies", "Chọn thư mục lưu các bản đã đánh số"),
    ("Save copies to…", "Lưu bản sao vào…"),
    ("Sort by name", "Xếp theo tên"),
    ("Add the PDF files to number, in the order the numbers run.", "Thêm các tệp PDF cần đánh số, theo đúng thứ tự số chạy."),
    ("Suffix", "Hậu tố"),
    ("First number", "Số bắt đầu"),
    ("Digits", "Số chữ số"),
    ("Top left", "Trên bên trái"),
    ("Top center", "Trên giữa"),
    ("Top right", "Trên bên phải"),
    ("Bottom left", "Dưới bên trái"),
    ("Bottom center", "Dưới giữa"),
    ("Bottom right", "Dưới bên phải"),
    ("The first page reads {text}", "Trang đầu ghi {text}"),
    ("The prefix and the suffix can have {n} characters each", "Tiền tố và hậu tố dài tối đa {n} ký tự mỗi phần"),
    ("The prefix and the suffix are one line each", "Tiền tố và hậu tố chỉ được một dòng mỗi phần"),
    ("No font here can write the character {c}", "Không có phông chữ nào viết được ký tự {c}"),
    ("Numbering… file {d} of {t}", "Đang đánh số… tệp {d} trên {t}"),
    ("Reading the files…", "Đang đọc các tệp…"),
    ("Only the first {n} files were added", "Chỉ thêm {n} tệp đầu tiên"),
    ("Number pages", "Đánh số trang"),
    ("is signed, and a numbered copy would break the signature", "đã ký số, đánh số sẽ làm hỏng chữ ký"),
    ("doesn't allow changes", "không cho phép sửa"),
    ("has no pages", "không có trang nào"),
    ("was changed after its numbers were worked out", "đã bị sửa sau khi tính số"),
    ("couldn't be numbered", "không đánh số được"),
    ("the copy couldn't be written", "không ghi được bản sao"),
    // Edit ▸ Search in a folder…
    ("Search in a folder…", "Tìm trong thư mục…"),
    ("Search in a folder", "Tìm trong thư mục"),
    ("Ignore accents", "Không phân biệt dấu"),
    ("Include subfolders", "Cả thư mục con"),
    ("Word or phrase to look for", "Từ hoặc cụm từ cần tìm"),
    ("Choose a folder to search", "Chọn thư mục cần tìm"),
    ("Choose folder…", "Chọn thư mục…"),
    ("No folder chosen", "Chưa chọn thư mục"),
    ("{matches} in {files}", "{matches} trong {files}"),
    ("The search stopped unexpectedly. {e}", "Việc tìm bị dừng đột ngột. {e}"),
    ("Looking for PDF files…", "Đang tìm các tệp PDF…"),
    ("Searching… file {d} of {t}", "Đang tìm… tệp {d} trên {t}"),
    (
        "Searches the text of every PDF in the folder. Scanned pages need text recognition first.",
        "Tìm trong chữ của mọi tệp PDF trong thư mục. Trang quét cần nhận dạng chữ trước.",
    ),
    ("There are no PDF files in this folder", "Thư mục này không có tệp PDF nào"),
    ("“{text}” was not found", "Không tìm thấy “{text}”"),
    ("Stopped before the end.", "Đã dừng khi chưa tìm hết."),
    (
        "Only the first {n} PDF files were searched. Choose a smaller folder for the others.",
        "Chỉ tìm trong {n} tệp PDF đầu tiên. Hãy chọn thư mục nhỏ hơn để tìm các tệp còn lại.",
    ),
    (
        "The folder holds too many files and folders: not all of it was searched. Choose a smaller folder.",
        "Thư mục có quá nhiều tệp và thư mục con nên chưa tìm hết. Hãy chọn thư mục nhỏ hơn.",
    ),
    (
        "The search stopped after {n} GB of files. Choose a smaller folder for the others.",
        "Đã dừng sau khi đọc {n} GB tệp. Hãy chọn thư mục nhỏ hơn để tìm các tệp còn lại.",
    ),
    (
        "The search stopped at {n} matches. Look for a longer phrase or choose a smaller folder.",
        "Đã dừng khi đủ {n} kết quả. Hãy tìm cụm từ dài hơn hoặc chọn thư mục nhỏ hơn.",
    ),
    ("needs a password to open", "cần mật khẩu để mở"),
    ("has no text, only scanned pages or pictures", "không có chữ, chỉ có trang quét hoặc ảnh"),
    ("is damaged or not a PDF", "bị hỏng hoặc không phải PDF"),
    ("is too large", "quá lớn"),
    ("may not be read", "không được phép đọc"),
    ("can't be read", "không đọc được"),
    ("Searching a folder needs the desktop app", "Tìm trong thư mục chỉ có ở bản cài trên máy tính"),
    // Upstream sync 2026-11-05: interface text whose Vietnamese craft-i18n (575cfde) doesn't have
    // yet. Drop a row once craft-i18n has it.
    ("1 line", "1 dòng"),
    ("{n} lines", "{n} dòng"),
    ("Add Tools to Hotbar", "Thêm công cụ vào thanh công cụ nhanh"),
    ("Background removal", "Làm trắng nền"),
    (
        "Cleans up the scanned pictures in place: recognized text, comments and links on the pages stay as they are.",
        "Làm sạch ảnh quét ngay trên trang: chữ đã nhận dạng, nhận xét và liên kết trên các trang được giữ nguyên.",
    ),
    ("Close menu", "Đóng menu"),
    ("Custom scale", "Tỷ lệ tùy chỉnh"),
    ("Despeckle", "Khử đốm"),
    ("Dock navigation rail on Left", "Neo thanh điều hướng bên trái"),
    ("Dock navigation rail on Right", "Neo thanh điều hướng bên phải"),
    ("Drag hotbar", "Kéo thanh công cụ nhanh"),
    ("Edge shadow removal", "Khử bóng mép"),
    ("Enhance", "Nâng cao chất lượng"),
    ("Enhance Scanned File", "Nâng cao chất lượng tệp quét"),
    ("Enhance scanned file…", "Nâng cao chất lượng tệp quét…"),
    ("Enhancing scans… image {d} of {t}", "Đang nâng cao chất lượng ảnh quét… ảnh {d} trên {t}"),
    (
        "Evens out the paper so a grey or yellowed background turns white, and darkens faint strokes. 0 is off.",
        "Làm đều màu giấy để nền xám hoặc ố vàng thành trắng, và làm đậm nét mờ. 0 là tắt.",
    ),
    (
        "Every line set in the style chosen for a level becomes a bookmark of that level, under a new first bookmark.",
        "Mỗi dòng có kiểu chữ đã chọn cho một cấp sẽ thành dấu trang ở cấp đó, nằm dưới một dấu trang đầu tiên mới.",
    ),
    (
        "Extend the docked toolbar along the entire side. Choose a side above to enable.",
        "Kéo dài thanh công cụ đã neo dọc hết cạnh. Chọn một cạnh ở trên để bật.",
    ),
    ("Float", "Thả nổi"),
    ("Freehand-Highlight", "Tô sáng tự do"),
    ("Full-side strip", "Dải hết cạnh"),
    ("General & Interface", "Chung và giao diện"),
    ("Hotbar settings", "Cài đặt thanh công cụ nhanh"),
    ("Hotbar settings / add tools", "Cài đặt thanh công cụ nhanh / thêm công cụ"),
    ("Hotbar tools", "Công cụ trên thanh công cụ nhanh"),
    ("Invert middle-button drag", "Đảo chiều kéo bằng nút giữa"),
    ("Layout & Sizing", "Bố cục và kích thước"),
    ("Level {n}", "Cấp {n}"),
    (
        "Lightens shadows along the edges of the scan, such as a book's gutter or a copier's dark border",
        "Làm sáng bóng tối dọc mép ảnh quét, như gáy sách hoặc viền tối của máy photo",
    ),
    ("Navigation rail side", "Cạnh đặt thanh điều hướng"),
    ("New bookmarks from text styles", "Dấu trang mới từ kiểu chữ"),
    ("New bookmarks from text styles…", "Dấu trang mới từ kiểu chữ…"),
    ("No scanned pages were cleaned up.", "Không có trang quét nào được làm sạch."),
    ("Page Properties", "Thuộc tính trang"),
    ("Page properties…", "Thuộc tính trang…"),
    (
        "Panning or auto-scrolling with the middle (wheel) button moves the page the other way.",
        "Kéo hoặc tự cuộn bằng nút giữa (con lăn) sẽ di chuyển trang theo chiều ngược lại.",
    ),
    ("Paste bookmarks", "Dán dấu trang"),
    ("Remove from hotbar", "Gỡ khỏi thanh công cụ nhanh"),
    (
        "Removes isolated dark specks such as dust and scanner noise. The only filter black and white scans take.",
        "Xóa các đốm tối rời rạc như bụi và nhiễu của máy quét. Đây là bộ lọc duy nhất áp dụng cho bản quét đen trắng.",
    ),
    ("Reset side panels", "Đặt lại các bảng bên"),
    ("Search all tools…", "Tìm trong mọi công cụ…"),
    ("Search settings…", "Tìm trong cài đặt…"),
    ("Show or hide the Tools panel", "Hiện hoặc ẩn bảng Công cụ"),
    ("Show or hide the side panel", "Hiện hoặc ẩn bảng bên"),
    ("Stick to a side:", "Gắn vào một cạnh:"),
    ("Tab Order", "Thứ tự tab"),
    ("This document has no text to make bookmarks from.", "Tài liệu này không có chữ để tạo dấu trang."),
    ("Toolbar size", "Cỡ thanh công cụ"),
    ("Unspecified", "Chưa chỉ định"),
    ("Use Column Order", "Theo thứ tự cột"),
    ("Use Document Structure", "Theo cấu trúc tài liệu"),
    ("Use Row Order", "Theo thứ tự hàng"),
    ("Vertical layout", "Bố cục dọc"),
    ("bold", "đậm"),
    ("italic", "nghiêng"),
    // Upstream sync 2026-11-14: OCR Verify, the print dialog and other new interface text whose
    // Vietnamese craft-i18n (575cfde) doesn't have yet. Drop a row once craft-i18n has it.
    ("Check for updates when PdfCraft starts", "Kiểm tra cập nhật khi Nexus PDF khởi động"),
    ("Open web and email addresses written in the page text", "Mở địa chỉ web và email viết trong chữ của trang"),
    (
        "Only web (http, https) and email addresses open, and PdfCraft asks first, as for other links.",
        "Chỉ mở địa chỉ web (http, https) và email, và Nexus PDF hỏi trước, như với các liên kết khác.",
    ),
    (
        "PdfCraft's checks now find no problems for {level}. This is not a validator result. Save to keep the changes.",
        "Bước kiểm tra của Nexus PDF nay không thấy lỗi nào cho {level}. Đây không phải kết quả của trình thẩm định. Hãy lưu để giữ các thay đổi.",
    ),
    (
        "PdfCraft's checks found no problems for {level}. This is not a validator result.",
        "Bước kiểm tra của Nexus PDF không thấy lỗi nào cho {level}. Đây không phải kết quả của trình thẩm định.",
    ),
    ("Edit description", "Sửa mô tả"),
    ("Show tab numbers", "Hiện số thứ tự tab"),
    (
        "The document changed. Reopen Document Properties to edit the current version.",
        "Tài liệu đã thay đổi. Mở lại Thuộc tính tài liệu để sửa bản hiện tại.",
    ),
    ("This document's script is asking", "Mã lệnh của tài liệu này đang hỏi"),
    (
        "This request comes from the document, not PdfCraft. Only enter a password if you trust this document.",
        "Yêu cầu này đến từ tài liệu, không phải từ Nexus PDF. Chỉ nhập mật khẩu nếu bạn tin tài liệu này.",
    ),
    ("Inherit Zoom", "Giữ mức thu phóng hiện tại"),
    ("Reading the drawing for snapping…", "Đang đọc bản vẽ để bắt điểm…"),
    (
        "Field names with + - * / and parentheses; put \\ before spaces in names.",
        "Tên trường kèm + - * / và dấu ngoặc; đặt \\ trước dấu cách trong tên.",
    ),
    ("Custom calculation script:", "Mã lệnh tính tùy chỉnh:"),
    (
        "This script is too long to edit here ({kib} KiB); its start is shown. It is kept as it is.",
        "Mã lệnh này quá dài để sửa ở đây ({kib} KiB); chỉ hiện phần đầu. Mã lệnh được giữ nguyên.",
    ),
    (
        "A script edited here can be at most 256 KiB long; that change wasn't made.",
        "Mã lệnh sửa ở đây dài tối đa 256 KiB; thay đổi đó chưa được thực hiện.",
    ),
    ("Engine", "Bộ nhận dạng"),
    ("Built-in", "Có sẵn"),
    ("Tesseract", "Tesseract"),
    ("Combine engines", "Kết hợp các bộ nhận dạng"),
    ("Straighten pages scanned sideways or upside down", "Xoay thẳng trang bị quét nằm ngang hoặc lộn ngược"),
    ("Straighten skewed text lines", "Nắn thẳng dòng chữ bị nghiêng"),
    ("Remove scan speckle", "Xóa đốm bẩn khi quét"),
    ("Black and white (binarize)", "Đen trắng (nhị phân hóa)"),
    ("Skip", "Bỏ qua"),
    (
        "Text can't be recognized yet: PdfCraft's recognition data is missing. Reinstall PdfCraft to add it.",
        // The suite has no "Nexus PDF" installer of its own to run again (QC 2026-12-23).
        "Chưa nhận dạng được vì máy chưa có dữ liệu nhận dạng chữ. Cài Tesseract kèm gói tiếng Việt, rồi mở lại hộp này.",
    ),
    (
        "Exported to {path}. Pages {pages} are scans whose text has not been recognized, so their words are missing: run Recognize text first.",
        "Đã xuất ra {path}. Trang {pages} là ảnh quét chưa nhận dạng chữ nên tệp xuất không có chữ của các trang này: hãy chạy Nhận dạng văn bản trước.",
    ),
    ("Skip pages that already have text", "Bỏ qua trang đã có chữ"),
    ("Pages with renderable text are left alone and reported as skipped", "Trang đã có chữ hiển thị được thì để nguyên và báo là đã bỏ qua"),
    ("Skip files that already have text", "Bỏ qua tệp đã có chữ"),
    (
        "In multiple files: a file with any text is its own skipped bucket, and nothing is written for it",
        "Khi chạy nhiều tệp: tệp nào đã có chữ thì xếp vào nhóm bỏ qua và không ghi gì cho tệp đó",
    ),
    ("Force OCR (override skip options)", "Bắt buộc OCR (bỏ qua các tùy chọn bỏ qua)"),
    ("Reads pages and files even where the skip options would leave them alone", "Đọc cả trang và tệp mà các tùy chọn bỏ qua lẽ ra để nguyên"),
    ("The searchable copies are written here under the source names", "Bản tìm kiếm được ghi vào đây, giữ tên tệp gốc"),
    ("A folder is asked for when a multiple-file run starts", "Khi bắt đầu chạy nhiều tệp sẽ hỏi chọn thư mục"),
    (
        "Several files have the same name, so their results would overwrite each other; nothing was written: {list}",
        "Có nhiều tệp trùng tên nên kết quả sẽ ghi đè lên nhau; chưa ghi gì: {list}",
    ),
    (
        "The output folder already holds files of these names; nothing was written: {list}",
        "Thư mục đầu ra đã có tệp mang các tên này; chưa ghi gì: {list}",
    ),
    ("{name}: {n} low-confidence word(s) on pages {pages}", "{name}: {n} từ độ tin cậy thấp ở các trang {pages}"),
    ("; {n} files already had text", "; {n} tệp đã có chữ sẵn"),
    ("; cancelled — {n} files were not run", "; đã hủy — {n} tệp chưa chạy"),
    ("Re-reading the region…", "Đang đọc lại vùng…"),
    ("Re-reading the page…", "Đang đọc lại trang…"),
    ("Downloading the text recognition models…", "Đang tải mô hình nhận dạng chữ…"),
    ("Couldn't download the text recognition models: {e}", "Không tải được mô hình nhận dạng chữ: {e}"),
    ("The re-read was cancelled; the words are unchanged", "Đã hủy đọc lại; các từ giữ nguyên"),
    (
        "The region was read again; its words were replaced (undo in the panel)",
        "Đã đọc lại vùng; các từ trong vùng đã được thay (hoàn tác trong bảng)",
    ),
    (
        "The page was read again; its words were replaced (undo in the panel)",
        "Đã đọc lại trang; các từ trên trang đã được thay (hoàn tác trong bảng)",
    ),
    (
        "Cancelled — {n} words were read on {m} of {t} pages; the rest were not read",
        "Đã hủy — đọc được {n} từ trên {m}/{t} trang; phần còn lại chưa đọc",
    ),
    ("OCR complete — no text recognized on this page.", "OCR xong — không nhận dạng được chữ nào trên trang này."),
    ("Read {n} words on {m} of {t} pages", "Đã đọc {n} từ trên {m}/{t} trang"),
    (
        "Accept or reject the OCR review of the other document before running OCR here",
        "Hãy chấp nhận hoặc từ chối phần soát OCR của tài liệu kia trước khi chạy OCR ở đây",
    ),
    ("Recognized text", "Chữ đã nhận dạng"),
    ("Word", "Từ"),
    ("Source page", "Trang gốc"),
    ("Auto-rotate", "Tự xoay"),
    ("Turns pages scanned sideways or upside down upright before reading", "Xoay thẳng trang bị quét nằm ngang hoặc lộn ngược trước khi đọc"),
    ("Deskew", "Chống nghiêng"),
    ("Straightens skewed text lines before reading", "Nắn thẳng dòng chữ bị nghiêng trước khi đọc"),
    ("Denoise", "Khử nhiễu"),
    ("A 3×3 median filter against scan speckle", "Bộ lọc trung vị 3×3 chống đốm bẩn khi quét"),
    ("Binarize", "Nhị phân hóa"),
    ("Sauvola binarization: ink to black, paper to white", "Nhị phân hóa Sauvola: mực thành đen, giấy thành trắng"),
    ("Run OCR", "Chạy OCR"),
    ("Cancel re-read", "Hủy đọc lại"),
    ("Accept", "Chấp nhận"),
    ("Reject", "Từ chối"),
    ("Page verified", "Đã soát trang"),
    ("Mark this page as reviewed (Ctrl+T)", "Đánh dấu trang này đã soát (Ctrl+T)"),
    ("Next uncertain", "Từ chưa chắc tiếp theo"),
    ("F8: next word to review; Shift+F8 goes back", "F8: từ cần soát tiếp theo; Shift+F8 để quay lại"),
    ("Previous uncertain", "Từ chưa chắc trước đó"),
    ("Shift+F8: the previous word to review", "Shift+F8: từ cần soát trước đó"),
    ("Primary only", "Chỉ bộ chính"),
    ("Confidence weighted", "Theo độ tin cậy"),
    ("ROVER vote", "Bỏ phiếu ROVER"),
    ("Both engines, combined as the Strategy says", "Cả hai bộ nhận dạng, kết hợp theo Chiến lược"),
    ("The built-in engine (pure Rust)", "Bộ nhận dạng có sẵn (viết bằng Rust)"),
    ("The tesseract program, run as an external process", "Chương trình tesseract, chạy thành tiến trình riêng"),
    ("Use the chosen engine's reading alone", "Chỉ dùng kết quả của bộ nhận dạng đã chọn"),
    ("Add a second engine's reading when the first is unsure", "Thêm kết quả của bộ thứ hai khi bộ thứ nhất chưa chắc"),
    ("Always read with both engines and merge the words", "Luôn đọc bằng cả hai bộ và gộp các từ"),
    ("Editable text", "Chữ sửa được"),
    ("Writes a new document of visible text; the scan is not changed", "Ghi ra tài liệu mới gồm chữ thấy được; bản quét không thay đổi"),
    ("PAGE", "TRANG"),
    ("AVG CONFIDENCE", "ĐỘ TIN CẬY TB"),
    ("LOW-CONFIDENCE WORDS", "TỪ ĐỘ TIN CẬY THẤP"),
    ("VERIFIED %", "% ĐÃ SOÁT"),
    ("ENGINE · STRATEGY", "BỘ NHẬN DẠNG · CHIẾN LƯỢC"),
    ("skipped", "đã bỏ qua"),
    ("verified", "đã soát"),
    ("{n} word(s) to review", "{n} từ cần soát"),
    ("Re-OCR this region", "OCR lại vùng này"),
    ("Re-OCR entire page", "OCR lại cả trang"),
    ("Accept entire page", "Chấp nhận cả trang"),
    ("Reject entire page", "Từ chối cả trang"),
    ("Click a word to inspect it; drag a rectangle to re-read part of the page", "Bấm vào một từ để xem; kéo một khung để đọc lại một phần trang"),
    ("CONFIDENCE", "ĐỘ TIN CẬY"),
    ("HIGH (>= 90%)", "CAO (>= 90%)"),
    ("MEDIUM (70-89%)", "TRUNG BÌNH (70-89%)"),
    ("LOW (< 70%)", "THẤP (< 70%)"),
    ("Select a word on the page to inspect it", "Chọn một từ trên trang để xem"),
    ("The selected word is gone; choose another", "Từ đã chọn không còn; hãy chọn từ khác"),
    ("removed", "đã xóa"),
    ("corrected", "đã sửa"),
    ("unreviewed", "chưa soát"),
    ("Corrected text (Enter commits)", "Chữ đã sửa (Enter để ghi)"),
    ("+ Dictionary", "+ Từ điển"),
    ("Verified", "Đã soát"),
    ("Undo the last review change (Ctrl+Z)", "Hoàn tác thay đổi soát gần nhất (Ctrl+Z)"),
    ("Suggestions", "Gợi ý"),
    ("The page's words were applied as one undoable step ({n} words)", "Đã áp dụng các từ của trang trong một bước hoàn tác được ({n} từ)"),
    ("Recognized text applied ({n} words, one undoable step)", "Đã áp dụng chữ nhận dạng ({n} từ, một bước hoàn tác được)"),
    ("Wrote {name}", "Đã ghi {name}"),
    ("Optimizing… reading the pages", "Đang tối ưu… đọc các trang"),
    ("Optimizing… reading page {d} of {t}", "Đang tối ưu… đọc trang {d}/{t}"),
    ("Discard embedded search index", "Bỏ chỉ mục tìm kiếm nhúng"),
    ("Discard external cross-references", "Bỏ tham chiếu chéo ra ngoài"),
    ("Detecting paper…", "Đang dò khổ giấy…"),
    ("Detecting…", "Đang dò…"),
    (
        "Selects paper size and orientation from the printer driver. For paper tray, print quality or other driver defaults, use Properties…",
        "Chọn khổ giấy và hướng giấy từ trình điều khiển máy in. Muốn chọn khay giấy, chất lượng in hay mặc định khác của trình điều khiển, dùng Thuộc tính…",
    ),
    ("Page setup dialog is not available on this system.", "Máy này không có hộp thoại Thiết lập trang."),
    ("Page Setup…", "Thiết lập trang…"),
    ("by", "×"),
    ("Creep:", "Bù gáy:"),
    (
        "Moves each sheet's pages toward the fold by this much more than the sheet outside it, so the margins match once the booklet is folded and trimmed.",
        "Dời trang của mỗi tờ vào phía nếp gấp nhiều hơn tờ bên ngoài đúng bằng mức này, để lề đều nhau khi gấp và xén cuốn sách nhỏ.",
    ),
    (
        "The creep moves the innermost sheet's pages too far for this many pages. Reduce Creep.",
        "Với số trang này, mức bù gáy đẩy trang của tờ trong cùng đi quá xa. Hãy giảm Bù gáy.",
    ),
    ("Columns and rows must each be 1 to 99.", "Số cột và số hàng mỗi loại phải từ 1 đến 99."),
    // Audit 2026-12-11 (craft-i18n 866aff71): interface text the Vietnamese catalog lacks. Drop a
    // row once craft-i18n has it.
    (
        "Part of the selected text is on a page whose text could not be read, so nothing was marked for redaction. Mark that page with a box instead.",
        "Một phần chữ đã chọn nằm trên trang không đọc được chữ, nên chưa đánh dấu xóa gì. Hãy đánh dấu trang đó bằng khung.",
    ),
    ("Bookmarks nested too deep to list could not be copied, so nothing was cut.", "Dấu trang lồng quá sâu nên không sao chép được; chưa cắt gì."),
    ("Bookmarks nested too deep to list were left out of the copy.", "Đã bỏ qua các dấu trang lồng quá sâu khi sao chép."),
    ("Edit attachment description", "Sửa mô tả tệp đính kèm"),
    (
        "The document changed while the dialog was open, so nothing was changed. Open the description editor again.",
        "Tài liệu đã thay đổi khi hộp thoại đang mở nên chưa thay đổi gì. Hãy mở lại phần sửa mô tả.",
    ),
    (
        "The document changed while the dialog was open, so nothing was changed. Open Page properties again to set the tab order.",
        "Tài liệu đã thay đổi khi hộp thoại đang mở nên chưa thay đổi gì. Hãy mở lại Thuộc tính trang để đặt thứ tự tab.",
    ),
    ("{list} and {last}", "{list} và {last}"),
    ("PDF/A and PDF/UA", "PDF/A và PDF/UA"),
    ("Its {standard} identification was written back on its own.", "Thông tin nhận dạng {standard} đã được ghi lại riêng."),
    (
        "Its {standard} identification couldn't be kept, so the file no longer says it conforms to {standard}.",
        "Không giữ được thông tin nhận dạng {standard}, nên tệp không còn ghi là tuân thủ {standard}.",
    ),
    ("The document's XMP metadata held the redacted text and was removed.", "Siêu dữ liệu XMP của tài liệu chứa nội dung đã xóa nên đã được gỡ bỏ."),
    ("Accept or reject the OCR review before closing this document", "Hãy chấp nhận hoặc từ chối phần soát OCR trước khi đóng tài liệu này"),
    ("Another file dialog is still open. This one will open when it closes.", "Một hộp chọn tệp khác vẫn đang mở. Hộp này sẽ mở khi hộp kia đóng."),
    ("Couldn't open {name}: the background worker stopped", "Không mở được {name}: tiến trình nền đã dừng"),
    ("Couldn't open {name}: {reason}", "Không mở được {name}: {reason}"),
    (
        "The form asks for the attached file {name}, which this document doesn't have.",
        "Biểu mẫu cần tệp đính kèm {name} nhưng tài liệu này không có.",
    ),
    ("The page's words were cleared (undo in the panel)", "Đã xóa các từ của trang (hoàn tác trong bảng)"),
    ("OCR results rejected.", "Đã từ chối kết quả OCR."),
    ("That is the source file; choose another destination", "Đó là tệp gốc; hãy chọn nơi lưu khác"),
    ("Review the recognition, then Accept to write the editable document", "Soát kết quả nhận dạng, rồi bấm Chấp nhận để ghi tài liệu sửa được"),
    ("Scanned pages are already being enhanced", "Đang nâng cao chất lượng trang quét"),
    ("Couldn't enhance the scanned pages", "Không nâng cao được chất lượng trang quét"),
    ("Enhancing the scanned pages was cancelled", "Đã hủy nâng cao chất lượng trang quét"),
    ("Not added: {names}. Combine takes PDFs, images and text files.", "Chưa thêm: {names}. Kết hợp chỉ nhận PDF, ảnh và tệp văn bản."),
    ("Fixed 1 hairline on 1 page", "Đã sửa 1 đường siêu mảnh trên 1 trang"),
    ("Fixed {n} hairlines on 1 page", "Đã sửa {n} đường siêu mảnh trên 1 trang"),
    ("{font}, {size} pt", "{font}, {size} pt"),
    ("The image is marked for redaction. Apply it with Redact a PDF", "Ảnh đã được đánh dấu che. Hãy áp dụng bằng Che nội dung trong PDF"),
    (
        "Signed and saved, but the form's postSign script couldn't finish: {e}",
        "Đã ký và lưu, nhưng mã lệnh sau khi ký của biểu mẫu chưa chạy xong: {e}",
    ),
    // Tesseract's reasons, which the OCR dialog looks up (engine `ocr.rs`).
    (
        "the tesseract program was not found (install it, or add it to the PATH)",
        "không tìm thấy chương trình tesseract (hãy cài đặt, hoặc thêm vào PATH)",
    ),
    ("still checking whether the tesseract program can run; try again in a moment", "đang kiểm tra chương trình tesseract; hãy thử lại sau giây lát"),
    // Notices the interface wrote in English without a lookup, and the interface's own reasons
    // that reach a notice or a dialog (said through `nexus_errors`).
    ("Another form script is active; this click was not run", "Một mã lệnh biểu mẫu khác đang chạy; lần bấm này chưa được thực hiện"),
    ("The form script timed out; its result was discarded", "Mã lệnh biểu mẫu chạy quá lâu; kết quả đã bị bỏ"),
    ("The form script stopped unexpectedly", "Mã lệnh biểu mẫu dừng bất ngờ"),
    ("The selected image field identity is invalid", "Ô ảnh đã chọn không còn hợp lệ"),
    ("The document changed while choosing the image; the picture was not applied", "Tài liệu đã thay đổi khi đang chọn ảnh; ảnh chưa được áp dụng"),
    ("the clipboard image is empty, malformed or exceeds size limits", "ảnh trong khay nhớ tạm trống, hỏng hoặc quá lớn"),
    ("the page is gone", "trang không còn nữa"),
    ("the selected region is empty or outside the page", "vùng đã chọn trống hoặc nằm ngoài trang"),
    ("the document is no longer open", "tài liệu không còn mở"),
    ("no words are left to apply on this page", "trang này không còn từ nào để áp dụng"),
    ("no words are left to apply: every word was removed or empty", "không còn từ nào để áp dụng: mọi từ đã bị xóa hoặc trống"),
    ("no words are left to write: every word was removed or empty", "không còn từ nào để ghi: mọi từ đã bị xóa hoặc trống"),
    ("the review is not ready", "phần soát chưa sẵn sàng"),
    ("the print job stopped unexpectedly", "lệnh in dừng bất ngờ"),
    ("no document is shown", "không có tài liệu nào đang hiển thị"),
    ("no document", "không có tài liệu"),
    ("nothing to sign", "không có gì để ký"),
    ("The saved signature has nothing to draw.", "Chữ ký đã lưu không có gì để vẽ."),
    ("the new document could not be opened", "không mở được tài liệu mới"),
    ("the document could not be opened", "không mở được tài liệu"),
    ("the document-open worker is unavailable", "tiến trình mở tài liệu không sẵn sàng"),
    ("the document-open worker has stopped", "tiến trình mở tài liệu đã dừng"),
    ("too many documents are waiting to open", "có quá nhiều tài liệu đang chờ mở"),
    ("opening failed unexpectedly in the background worker", "việc mở tệp gặp lỗi bất ngờ ở tiến trình nền"),
    // QC bấm khắp nơi 14/12 (NexusOffices #203): Preferences › Recent files, still English in
    // craft-i18n's Vietnamese catalog.
    ("Recent files to keep", "Số tệp gần đây được giữ"),
    ("Lowering this forgets the oldest files. At 0 there is no list.", "Giảm số này thì các tệp cũ nhất bị quên. Đặt 0 thì không giữ danh sách."),
    // Find & redact ▸ Patterns: the Vietnamese patterns, and the one the catalog lacks.
    ("Vietnamese ID Numbers", "Số CCCD/CMND"),
    ("Vietnamese Tax Codes", "Mã số thuế"),
    ("IBAN Numbers", "Số IBAN"),
    // Replace: characters the paragraph's font lacks were drawn in another font.
    ("{n} drawn partly in a stand-in font ({fonts})", "{n} chỗ có chữ vẽ bằng phông thay thế ({fonts})"),
    // Format text: spacing of a paragraph (nexus_paragraph_ui.rs).
    ("Line spacing, × font size", "Giãn dòng, × cỡ chữ"),
    ("Before", "Trước"),
    ("After", "Sau"),
    ("Space before", "Khoảng cách trước đoạn"),
    ("Space after", "Khoảng cách sau đoạn"),
    ("Align and distribute", "Căn thẳng và dàn đều"),
    ("Align objects", "Căn thẳng đối tượng"),
    ("Distribute objects", "Dàn đều đối tượng"),
    ("Align left edges", "Căn thẳng mép trái"),
    ("Align centres", "Căn thẳng tâm theo chiều dọc"),
    ("Align right edges", "Căn thẳng mép phải"),
    ("Align top edges", "Căn thẳng mép trên"),
    ("Align middles", "Căn thẳng tâm theo chiều ngang"),
    ("Align bottom edges", "Căn thẳng mép dưới"),
    ("Distribute across", "Dàn đều theo chiều ngang"),
    ("Distribute down", "Dàn đều theo chiều dọc"),
    ("Select at least three objects", "Chọn ít nhất ba đối tượng"),
    ("These objects are already in place.", "Các đối tượng này đã thẳng và đều."),
    ("These texts are drawn as one and can't be moved apart.", "Các đoạn chữ này được vẽ liền nhau nên không tách ra được."),
    (
        "Objects on page {page} now cover one another. Undo, or move them apart.",
        "Các đối tượng ở trang {page} đang đè lên nhau. Hãy hoàn tác hoặc dời chúng ra.",
    ),
    (
        "The text on page {page} now covers what stands below it or runs off the page. Undo, shorten it or make it smaller.",
        "Chữ ở trang {page} đang đè lên nội dung bên dưới hoặc chạy ra ngoài trang. Hãy hoàn tác, rút ngắn hoặc giảm cỡ chữ.",
    ),
    // Export a PDF with scanned pages (nexus_office_export.rs).
    ("Export to DOCX", "Xuất ra DOCX"),
    ("Export to XLSX", "Xuất ra XLSX"),
    ("Export to PPTX", "Xuất ra PPTX"),
    ("Export to HTML", "Xuất ra HTML"),
    ("Export to RTF", "Xuất ra RTF"),
    ("Check the recognized text", "Soát lại chữ đã nhận dạng"),
    ("No text was recognized", "Không nhận dạng được chữ nào"),
    ("No engine on this computer reads this language.", "Máy này chưa có bộ nhận dạng đọc được ngôn ngữ này."),
    ("Vietnamese and English", "Tiếng Việt và tiếng Anh"),
    (
        "The words are exported as text you can edit. The open document is not changed; a page that can't be read is exported as before.",
        "Chữ xuất ra sửa được. Tài liệu đang mở không đổi; trang nào không đọc được thì xuất như trước.",
    ),
    (
        "No text could be recognized on pages {pages}: their words are missing.",
        "Không nhận dạng được chữ ở trang {pages}: tệp xuất ra thiếu chữ của các trang này.",
    ),
    ("Tables on pages {pages} were exported as paragraphs.", "Bảng ở trang {pages} được xuất thành đoạn văn."),
    ("Wait for the job in progress to finish, then export again", "Hãy chờ việc đang chạy xong rồi xuất lại"),
    ("Wait for the export in progress to finish", "Hãy chờ lần xuất đang chạy xong"),
    ("Couldn't export the document", "Không xuất được tài liệu"),
    ("The export was cancelled; no file was written", "Đã hủy xuất; không ghi tệp nào"),
    // Replace in a table cell (`find_replace::Skip::TooLong`).
    ("too long for its table cell", "quá dài so với ô bảng"),
    ("{n} set smaller to fit its table cell", "{n} chỗ thu nhỏ chữ cho vừa ô bảng"),
    // Labels the click sweep of 2026-12-23 found in English (#59; #61 dropped them by mistake).
    ("Has comments", "Có nhận xét"),
    ("Has bookmarks", "Có dấu trang"),
    ("Has form fields", "Có trường biểu mẫu"),
    ("Has layers", "Có lớp"),
    ("Has attachments", "Có tệp đính kèm"),
    ("Signed", "Đã ký"),
    ("The file no longer exists", "Tệp không còn ở đó nữa"),
    ("The file has no parent directory", "Tệp không nằm trong thư mục nào"),
    ("Could not reveal the file in the system file manager", "Không mở được thư mục chứa tệp"),
    ("File reveal is not available on this platform", "Máy này không hỗ trợ mở thư mục chứa tệp"),
    ("By name at time, date", "Người đóng, giờ, ngày"),
    ("This document lists no layers to show.", "Tài liệu này không có lớp nào để hiện."),
    ("Remove \"{name}\" from this list? The file itself is not deleted.", "Bỏ \"{name}\" khỏi danh sách này? Tệp không bị xóa."),
    ("1,234.01 (red)", "1,234.01 (đỏ)"),
    ("(1,234.01) (red)", "(1,234.01) (đỏ)"),
    // Committing typed text while the form's scripts bring another document forward (#10970).
    (
        "The form's scripts switched to another document, so your text was not added. It is still in its box: try again.",
        "Kịch bản của biểu mẫu đã chuyển sang tài liệu khác nên chữ bạn gõ chưa được thêm. Chữ vẫn còn trong khung, hãy thử lại.",
    ),
];

/// Plural messages (`trn`) the Vietnamese catalog lacks: (English one, English other,
/// Vietnamese). Vietnamese has one form (CLDR "other"), so one row says every count. Same
/// audit; drop a row once craft-i18n has it.
const PLURALS: &[(&str, &str, &str)] = &[
    ("Recognize text on {n} scanned page", "Recognize text on {n} scanned pages", "Nhận dạng chữ ở {n} trang quét"),
    (
        "Text was recognized on {n} scanned page. Check it, the numbers above all.",
        "Text was recognized on {n} scanned pages. Check them, the numbers above all.",
        "Đã nhận dạng chữ ở {n} trang quét. Hãy soát lại, nhất là các con số.",
    ),
    (
        "{n} pasted bookmark points past the last page of this document and has no destination.",
        "{n} pasted bookmarks point past the last page of this document and have no destination.",
        "{n} dấu trang vừa dán trỏ quá trang cuối của tài liệu nên không có đích.",
    ),
    (
        "{n} more message from the form's scripts was left out.",
        "{n} more messages from the form's scripts were left out.",
        "Đã bỏ qua {n} thông báo khác từ mã lệnh của biểu mẫu.",
    ),
    ("Cleaned up the scan on {n} page.", "Cleaned up the scans on {n} pages.", "Đã làm sạch ảnh quét trên {n} trang."),
    ("{n} page is not a scan.", "{n} pages are not scans.", "{n} trang không phải trang quét."),
    (
        "{n} image was left as it was (page {p}: {why}).",
        "{n} images were left as they were (page {p}: {why}, …).",
        "{n} ảnh được giữ nguyên (ví dụ trang {p}: {why}).",
    ),
    ("{n} match", "{n} matches", "{n} kết quả"),
    ("{n} numbered copy was written.", "{n} numbered copies were written.", "Đã lưu {n} bản đã đánh số."),
    ("{n} file could not be numbered:", "{n} files could not be numbered:", "{n} tệp không đánh số được:"),
    ("{n} page", "{n} pages", "{n} trang"),
    ("{n} file could not be searched", "{n} files could not be searched", "{n} tệp không tìm được"),
    ("{n} page could not be searched", "{n} pages could not be searched", "{n} trang không tìm được"),
    ("and {n} more match in this file", "and {n} more matches in this file", "và {n} kết quả nữa trong tệp này"),
    ("{n} file", "{n} files", "{n} tệp"),
    ("then {n} more action", "then {n} more actions", "rồi thêm {n} thao tác"),
];

/// The Nexus Vietnamese for the plural message `one`/`other` when `lang` is Vietnamese, with
/// `{n}` still to fill.
pub(super) fn plural(lang: &str, one: &str, other: &str) -> Option<&'static str> {
    if lang != "vi" {
        return None;
    }
    PLURALS.iter().find(|(o, t, _)| *o == one && *t == other).map(|(_, _, vi)| *vi)
}

static MAP: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| ROWS.iter().copied().collect());

/// The Nexus Vietnamese for `key` when `lang` (a language code) is Vietnamese.
pub(super) fn get(lang: &str, key: &str) -> Option<&'static str> {
    if lang == "vi" { MAP.get(key).copied() } else { None }
}

#[cfg(test)]
mod tests {
    use super::ROWS;
    use crate::i18n::{Lang, current, has, menu_label, set_current, t, tr, tr_ctx};

    /// With the Vietnamese catalog embedded, every Nexus row shows in Vietnamese through the
    /// interface lookups (`tl!`, contexts, `has`), English stays English, and craft-i18n's own
    /// rows still come from there.
    #[test]
    fn nexus_rows_show_in_a_vietnamese_interface() {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let Some(vi) = Lang::from_code("vi") else { panic!("the Vietnamese catalog is embedded") };
        let before = current();
        set_current(vi);
        for (en, want) in ROWS {
            assert_eq!(tr(vi, en), *want, "{en:?}");
            assert_eq!(t(en), *want, "{en:?} through tl!");
            assert_eq!(tr_ctx(vi, "no such context", en), *want, "{en:?} with a context without its own row");
            assert!(has(vi, en), "{en:?} counts as translated");
        }
        // A command without an `@id` row of its own: its menu label is the overlay's.
        assert_eq!(menu_label("no.such.command", "Paste bookmarks"), "Dán dấu trang");
        set_current(Lang::EN);
        for (en, _) in ROWS {
            // English keeps the key, with upstream's name read as Nexus PDF (`brand`).
            assert_eq!(t(en), en.replace("PdfCraft", "Nexus PDF"), "English keeps {en:?}");
        }
        set_current(before);
        assert_eq!(tr(vi, "Close"), "Đóng", "a row of craft-i18n's own catalog");
    }

    /// Nexus PDF's own words in a Vietnamese interface, with the catalogs embedded: the save
    /// prompt as Nexus words it, the product named Nexus PDF (never PdfCraft) in craft-i18n's
    /// translations and in English keys, and the export labels naming the format.
    #[test]
    fn nexus_strings_show_in_vietnamese_with_the_nexus_brand() {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let Some(vi) = Lang::from_code("vi") else { panic!("the Vietnamese catalog is embedded") };
        assert_eq!(tr(vi, "Save changes?"), "Lưu thay đổi?");
        assert_eq!(tr(vi, "Save changes to “{name}” before closing?"), "Lưu thay đổi của “{name}” trước khi đóng?");
        let about = tr(vi, "About PdfCraft");
        assert!(about.starts_with("Giới thiệu") && about.contains("Nexus PDF") && !about.contains("PdfCraft"), "{about}");
        let welcome = tr(vi, "Welcome to PdfCraft");
        assert!(welcome.contains("Nexus PDF") && !welcome.contains("PdfCraft"), "{welcome}");
        assert_eq!(tr(vi, "Export to Word…"), "Xuất ra DOCX…");
        assert_eq!(tr(Lang::EN, "About PdfCraft"), "About Nexus PDF");
    }

    /// Words the QC of 2026-12-23 found wrong or said three ways: redaction says "che" (cover),
    /// the search's ready-made patterns are not "Họa tiết" (ornament), cropping is not cutting,
    /// and missing recognition data doesn't ask for a "Nexus PDF" installer the suite hasn't got.
    #[test]
    fn redaction_patterns_cropping_and_recognition_are_said_plainly() {
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let Some(vi) = Lang::from_code("vi") else { panic!("the Vietnamese catalog is embedded") };
        for (en, want) in [
            ("Patterns", "Mẫu có sẵn"),
            ("Find text and redact", "Tìm và đánh dấu che"),
            ("Mark all", "Đánh dấu tất cả"),
            ("Redact", "Che nội dung"),
            ("Redact pages", "Che cả trang"),
            ("Cut pages", "Cắt để dán"),
            ("Crop pages", "Xén lề trang"),
        ] {
            assert_eq!(tr(vi, en), want, "{en:?}");
        }
        let missing = tr(vi, "Text can't be recognized yet: PdfCraft's recognition data is missing. Reinstall PdfCraft to add it.");
        assert!(missing.contains("Tesseract") && !missing.contains("Nexus PDF") && !missing.contains("cài đặt lại"), "{missing}");
    }

    /// Each plural row keeps the `{placeholders}` of its English forms, and `trn` says it.
    #[test]
    fn plural_rows_keep_their_placeholders_and_are_said() {
        let holes = |s: &str| {
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(h, _)| h.to_string())).collect();
            v.sort();
            v.dedup();
            v
        };
        for (one, other, vi) in super::PLURALS {
            assert_eq!(holes(one), holes(vi), "{one:?}");
            assert_eq!(holes(other), holes(vi), "{other:?}");
        }
        if !crate::i18n::needs_catalogs() {
            return;
        }
        let Some(vi) = Lang::from_code("vi") else { panic!("the Vietnamese catalog is embedded") };
        for n in [1, 3] {
            let said = crate::i18n::trn(vi, n, "{n} match", "{n} matches");
            assert!(said.contains(&n.to_string()) && !said.contains("match"), "{said}");
        }
        assert!(crate::i18n::trn(Lang::EN, 3, "{n} match", "{n} matches").contains("matches"), "English keeps its forms");
    }

    /// Each key once, each translation non-empty, with the key's `{placeholders}` and trailing `…`.
    #[test]
    fn rows_are_unique_and_keep_their_placeholders() {
        let mut seen = std::collections::HashSet::new();
        for (en, vi) in ROWS {
            assert!(seen.insert(*en), "{en:?} is listed twice");
            assert!(!vi.trim().is_empty(), "{en:?} has no Vietnamese");
            let holes = |s: &str| {
                let mut v: Vec<String> = s.split('{').skip(1).filter_map(|p| p.split_once('}').map(|(h, _)| h.to_string())).collect();
                v.sort();
                v
            };
            assert_eq!(holes(en), holes(vi), "{en:?}: placeholders differ");
            assert_eq!(en.ends_with('…'), vi.ends_with('…'), "{en:?}: a trailing … in one needs one in the other");
        }
    }
}
