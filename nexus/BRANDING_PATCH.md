# BRANDING_PATCH

Danh sách file mà nhánh `nexus` sửa so với upstream vì lý do thương hiệu.
Mỗi mục là đường dẫn file chính xác trong dấu backtick (không dùng glob/thư mục).

Giá trị: sản phẩm **Nexus PDF**, bộ **NexusOffice**, nhà phát hành **SonnyTech**, app id
`vn.sonnytech.nexus.pdf`, tài sản phát hành `NexusPDF-*`, binary cài đặt `nexus-pdf`/`nexus-pdf-cli`
(MSI, zip portable, deb/rpm/AppImage/tar, zip CLI macOS; tên build Cargo vẫn là `pdfcraft`/`pdfcraft-cli`,
bundle macOS `Nexus PDF.app` với executable `NexusPDF`). Thư mục người dùng: `NexusPDF` (macOS/Windows),
`nexuspdf` (XDG), `NexusPDFData` (portable) — một nguồn duy nhất `crates/engine/src/nexus.rs`. Không có
khoảng trắng và dạng XDG là chữ thường của nó, để `eframe::storage_dir` (macOS giữ tên nhưng đổi khoảng
trắng, Linux bỏ khoảng trắng và viết thường) và các đường dẫn tự dựng (khôi phục, clipboard, Digital IDs,
socket một phiên bản) cùng ra **một** thư mục trên mọi nền tảng, như `PdfCraft`/`pdfcraft` của upstream
(review T10 vòng 1; test `settings_dir_survives_eframe_normalisation`).

Nguồn của bản build (About, `crates/engine/src/nexus.rs` `SOURCE_URL`, MCP `websiteUrl`, CLI `--version`, metadata gói, README):
`https://github.com/sonnytech-vn/pdfcraft` (tổ chức sẽ được tạo và repo chuyển sang; GitHub chuyển hướng URL cũ). Chưa đổi
(chức năng, không phải nguồn): kiểm tra cập nhật (`apps/pdfcraft/src/updates.rs` gọi `api.github.com/repos/nhdai111983/pdfcraft`,
`crates/ui-egui/src/updates.rs` `RELEASES_PAGE`), remote git, workflow đồng bộ upstream, `GITHUB_REPOSITORY`/zsync của bản
phát hành. Sau khi chuyển repo, cần đổi hai hằng của kiểm tra cập nhật cùng lúc.

Giữ nguyên định danh máy (không hiện cho người dùng): ProgId `Sonnytech.NexusPDF.Document`, khoá registry
`Software\Sonnytech\Nexus PDF\…` (Capabilities, Shortcuts) và giá trị `RegisteredApplications\NexusPDF`, `UpgradeCode`
và GUID component WiX, app id `vn.sonnytech.nexus.pdf` (chữ thường), thư mục người dùng `NexusPDF`/`nexuspdf`/`NexusPDFData`,
`serverInfo.name = "pdfcraft"`, tên crate, biến `PDFCRAFT_*`, email maintainer `nhdai111983@users.noreply.github.com`.

Đổi thương hiệu 2026-10-23: Sonnytech → SonnyTech, NexusOffices → NexusOffice (Nexus PDF và các tên binary/tài sản
không đổi). `ATTRIBUTION.toml` đổi tác giả thành "SonnyTech (NexusOffice)" và cập nhật sha256 của hai file SVG đã sửa
chú thích; `ATTRIBUTION.md` sinh lại bằng `cargo xtask assets --write`.

Không đổi (spec §4.4): tên crate `pdfcraft-*` (và `short_name` trong `xtask/src/layers.rs`), biến
`PDFCRAFT_*`, URI `pdfcraft://doc/…` (tài nguyên MCP), `postMessage` `pdfcraft:*` của bản web, khoá
eframe storage `pdfcraft`/`printcraft`, MCP `serverInfo.name = "pdfcraft"` (định danh máy client cấu
hình theo), khoá i18n tiếng Anh trong 22 catalog `.tsv` (không sửa catalog), khoá định dạng ghi vào
PDF (`/PCUndrawn`, `/PCHelv`, dấu nội dung `q %PdfCraft`), log target `pdfcraft*` và tên file log
`pdfcraft.log`, tên thread/thư mục tạm `pdfcraft-*`, id DOM `pdfcraft`, khoá plist
`PdfCraftVersion`/`PdfCraftBuildCommit`, thư mục model OCR `share/pdfcraft/models` cho FreeBSD/Flatpak (chưa phát hành; Linux deb/rpm/tar/AppImage
dùng `share/nexus-pdf/models`),
Id phần tử WiX (`PdfcraftApp`…; chỉ là định danh trong MSI, không hiển thị).

Cơ chế chính:
- `crates/ui-egui/src/i18n/brand.rs` (file mới) — `pub fn brand(s) -> Cow<str>` thay
  `PdfCraft → Nexus PDF`, `ArtCraft → NexusOffice`. Áp **một lần** trong đường tra chuỗi:
  `LangInfo::catalog()` brand mọi bản dịch khi nạp catalog; tra chuỗi chưa dịch (English, hoặc
  catalog thiếu) brand khoá **chỉ khi khoá có trong một catalog** (`branded_key`), nên văn bản người
  dùng (tên file, giá trị trường, tác giả…) không bao giờ bị viết lại. `upstream_key` cho phép thông
  điệp engine đã đổi tại nguồn ("reinstall Nexus PDF") vẫn tìm được bản dịch upstream. Bất biến
  "không bao giờ áp cho văn bản người dùng" ghi trong doc comment của `tr`/`t`.
- `crates/engine/src/nexus.rs` (file mới) — hằng `APP_NAME`, `APP_ID`, `APP_BIN`, `CLI_BIN`,
  `SETTINGS_DIR(_XDG)`, `PORTABLE_DATA_DIR`, `PORTABLE_MARKER`, `DEFAULT_AUTHOR`, `SOURCE_URL`, câu ghi
  công (en/vi) và bản quyền upstream.
- `crates/ui-egui/src/nexus.rs` (file mới) — logo Nexus PDF **vẽ bằng code** (ô đỏ, trang giấy, chữ N
  nối hai nút vàng; không file ảnh, không gì của ArtCraft), các dòng About và thẻ đầu màn hình Home.

## File thương hiệu

| File | Lý do | Thay được bằng white-label? |
|---|---|---|
| `crates/ui-egui/src/i18n.rs` | `mod brand; mod nexus_catalog; pub use brand::brand;` — đồng bộ 05/11: catalog sang craft-i18n (`craft_i18n::I18n`, nhúng từ `CRAFT_I18N_DIR`), nên brand ở đường tra: `tr()` tra `brand::vendor_free` (nhãn gọi tên sản phẩm Microsoft — "Export to Word…", "Microsoft Word (.docx)", "To Word"… — hiện tên định dạng DOCX/PPTX, en và vi), rồi bảng phủ tiếng Việt `nexus_catalog`, rồi craft-i18n (bản dịch qua `brand::branded`, giữ một lần mỗi chuỗi), rồi khoá upstream qua `upstream_key`, khoá chưa dịch qua `branded_key` (chỉ khi là khoá của một catalog nhúng; bản build không có catalog brand mọi khoá); `tr_ctx`/`tr_id`/`menu_label` cũng tra `vendor_free`/bảng phủ và brand; `trn` brand kết quả; `has()` tính cả bảng phủ và `upstream_key`; doc comment bất biến | Có — hook "display name" trong i18n |
| ~~`crates/ui-egui/src/i18n/catalog.rs`~~ | Upstream xoá (đồng bộ 05/11: catalog sang craft-i18n); `map_translations` không còn, brand chuyển sang đường tra (`i18n.rs`, `brand::branded`) | — |
| `crates/ui-egui/src/i18n/tests.rs` | Test `ui_literals_naming_upstream_are_branded_in_every_language` (dùng `ui_literals()` của upstream) | Đi cùng `i18n.rs` |
| `crates/ui-egui/src/widgets.rs` | Bỏ `artcraft_logo`/`artcraft_mark` (`include_bytes!` từ `docs/brand/`: logo ArtCraft không còn biên dịch vào binary); `community_links` không còn nút Discord đặc biệt | Có |
| `crates/ui-egui/src/dialogs.rs` | About: logo Nexus vẽ bằng code + tên `APP_NAME`; thay "Part of" + wordmark ArtCraft bằng `nexus::about_lines` (bộ NexusOffice/SonnyTech, câu ghi công, bản quyền upstream) | Có |
| `crates/ui-egui/src/home.rs` | Thẻ "Join the ArtCraft community"/Discord → `nexus::home_card` (logo, NexusOffice, link mã nguồn) | Có |
| `crates/ui-egui/src/chrome.rs` | Bỏ nút Discord trên thanh tiêu đề và bề rộng giữ chỗ cho nó | Có — `COMMUNITY_URL` tuỳ chọn |
| `crates/ui-egui/src/lib.rs` | `pub mod nexus;` | Có — `APP_NAME` |
| `crates/ui-egui/src/app.rs` | Tiêu đề cửa sổ `"{tài liệu} — Nexus PDF"` (đồng bộ 29/10: upstream chuyển vòng lặp frame từ `lib.rs` sang `app.rs`) | Có — `APP_NAME` |
| `crates/ui-egui/src/menus.rs` | Mới ở upstream (menu craft-menu, menu gốc macOS): `APP_NAME` = `engine::nexus::APP_NAME` (About/Hide/Quit "Nexus PDF"); menu Help chỉ còn `help.github` (bỏ `help.app_page`, `help.website`, `help.discord` — lệnh không có trong bản Nexus) | Có — `APP_NAME` |
| `crates/ui-egui/src/platform/updates.rs` | **Tự cập nhật của upstream tắt hẳn** (`nexus::UPDATES_THROUGH_INSTALLER`): không kiểm tra lúc khởi động hay khi bấm, không tải/không cài (upstream #4654 dùng `craft_update` hỏi `storytold/pdfcraft` và có thể thay app Nexus bằng PdfCraft); Help ▸ Check for updates mở hộp `installer_dialog` báo "phiên bản mới đến qua trình cài đặt NexusOffices" (en/vi, `nexus::updates_message`) thay `CheckResultDialog` của craft-update (đồng bộ 05/11); `RELEASES_PAGE` và `nexus::UPDATE_APP` vẫn trỏ fork phòng khi bật lại | Có — cờ build |
| `crates/ui-egui/src/platform/portable.rs` | Marker `NexusPDF.portable`, thư mục `NexusPDFData` (từ `engine::nexus`) | Có |
| `crates/ui-egui/src/persist/recovery.rs` | Thư mục khôi phục `NexusPDF/Recovery` / `nexuspdf/recovery` — không mở/xoá autosave của PdfCraft | Có |
| `crates/ui-egui/src/canvas/image_pick.rs` | Thư mục cache clipboard `NexusPDF/Clipboard` / `nexuspdf/clipboard`; tên file mặc định `Nexus PDF` | Có |
| `crates/ui-egui/src/tools/sign_ui.rs` | Doc comment thư mục Digital IDs (theo thư mục khôi phục) | Đi cùng `recovery.rs` |
| `crates/ui-egui/src/workflows/web_print.rs` | `<title>` trang in của bản web | Có |
| `crates/ui-egui/tests/it/ui.rs` | Test bố cục thanh tab so với nút "Keyboard shortcuts" (không còn Discord); "Welcome to Nexus PDF" | Đi cùng `chrome.rs`/brand |
| `crates/ui-egui/tests/it/links.rs` | Không còn Discord/ArtCraft; Home/About mở repo fork | Đi cùng `links.rs` |
| `crates/ui-egui/tests/it/updates.rs` | Viết lại cho Nexus: hộp thoại nêu trình cài đặt NexusOffice (en, vi), không nguồn phát hành nào bị hỏi, kể cả khi bật kiểm tra lúc khởi động | Đi cùng `platform/updates.rs` |
| `crates/ui-egui/tests/it/accessibility.rs` | Tiêu đề cửa sổ "— Nexus PDF" | Đi cùng `lib.rs` |
| `crates/ui-egui/tests/it/viewer.rs` | Tiêu đề cửa sổ "— Nexus PDF" | Đi cùng `lib.rs` |
| `crates/ui-egui/tests/it/pickers.rs` | "Welcome to Nexus PDF" | Đi cùng brand |
| `crates/ui-egui/tests/it/signing.rs` | Nhãn kho khoá Windows nêu Nexus PDF | Đi cùng brand |
| `crates/engine/src/lib.rs` | `pub mod nexus;` | Có |
| `crates/engine/src/document.rs` | Thông điệp trường biểu mẫu không vẽ được ký tự nêu `APP_NAME` (đồng bộ 29/10: chuyển từ `lib.rs`) | Có |
| `crates/engine/src/xfa_form.rs` | Thông điệp dữ liệu XFA bị mất nêu `APP_NAME` (chuyển từ `lib.rs`) | Có |
| `crates/engine/src/links.rs` | Bỏ `DISCORD`, `WEBSITE` (getartcraft); `APP_PAGE`/`GITHUB` → repo fork; `LINKS` chỉ còn "PdfCraft on GitHub" (khoá catalog → "Nexus PDF on GitHub"); test URL | Có |
| `crates/engine/src/links/tests.rs` | Test `urls_point_at_the_nexus_source` (upstream tách test khỏi `links.rs`) | Đi cùng `links.rs` |
| `crates/engine/src/commands.rs` | Bỏ lệnh `help.discord`, `help.website`, `help.app_page` (ArtCraft) | Có |
| `crates/create/src/lib.rs` | `/Producer (Nexus PDF)` ghi vào PDF mới | Có — tên app qua tham số |
| `crates/sign/src/pdf/signing.rs` | `/Prop_Build /App /Name /NexusPDF` (một tên PDF, không khoảng trắng thoát) trong chữ ký và dấu thời gian (đồng bộ 29/10: upstream tách `pdf.rs` thành `pdf/*`) | Có |
| `crates/sign/src/pdf/types.rs` | `WORDINGS`: "Nexus PDF can't check this signature yet", "critical extensions Nexus PDF does not recognize" (cả câu mới của upstream về chứng chỉ trung gian); khoá catalog upstream vẫn khớp nhờ `upstream_key` | Có |
| `crates/sign/src/pdf/listing.rs` | Đồng bộ 14/11 (mới ở upstream): "…for Nexus PDF to read them all" khi form quá nhiều trường (cùng câu ở `types.rs`, `signing.rs`) | Có |
| `crates/fonts/src/shaped_text.rs` | Đồng bộ 14/11 (upstream dời việc dựng phông Type 3 chữ trộn script vào đây): họ phông dự phòng "Nexus PDF Shaped Text", như trước ở `edit/src/added/draw.rs` | Có |
| `crates/ocr/src/ocrs.rs` | Đồng bộ 14/11 (upstream dời `Models` vào đây): `dirs_beside_exe` thêm `../share/nexus-pdf/models` (gói Linux Nexus), như trước ở `ocr/src/lib.rs` | Có |
| `apps/pdfcraft-web/src/api.rs` | Đồng bộ 14/11 (mới ở upstream): cảnh báo console "Nexus PDF: couldn't install window.…" | Có |
| `crates/ui-egui/src/canvas/tests.rs` | Đồng bộ 14/11 (test mới của upstream): thanh "trang có nội dung bị cắt" hiển thị "Nexus PDF can read" (nhãn tra qua brand) | Đi cùng brand |
| `crates/sign/src/pdf/validate.rs` | Thông điệp kiểm tra chữ ký nêu Nexus PDF, kể cả lý do mới "/DSS holds more revocation evidence than Nexus PDF reads" | Có |
| `crates/sign/src/x509.rs` | Thông điệp phần mở rộng chứng chỉ nêu Nexus PDF (cả câu mới về chứng chỉ trung gian) | Có |
| `crates/sign/src/windows.rs` | Thông điệp bỏ qua khoá Windows nêu Nexus PDF | Có |
| `crates/preflight/src/icc.rs` | Mô tả hồ sơ ICC nhúng vào PDF: `sRGB (Nexus PDF)` | Có |
| `crates/ocr/src/lib.rs` | Lỗi thiếu model OCR: "reinstall Nexus PDF" (CLI/MCP/UI; bản dịch vẫn khớp nhờ `upstream_key`) ; `Models::dirs_beside_exe` thêm `../share/nexus-pdf/models` (gói Linux Nexus) + ca test bố cục gói | Có |
| `crates/edit/src/added/layout.rs` | Lỗi thiếu phông Ả Rập/Hebrew (đồng bộ 29/10: upstream tách `added.rs`) | Có |
| `crates/edit/src/added/draw.rs` | Họ phông Type 3 ghi vào PDF `Nexus PDF Shaped Text` | Có |
| `crates/edit/src/text/fallback.rs` | Lỗi thiếu phông dự phòng nêu Nexus PDF (upstream tách `text.rs`; nay hai chỗ "fallback fonts") | Có |
| `crates/annot/src/modify.rs` | Cảnh báo không vẽ lại được ghi chú nêu Nexus PDF | Có |
| `crates/redact/src/lib.rs` | Lỗi redact chữ dọc nêu Nexus PDF | Có |
| `crates/xfa/src/pdf.rs` | Ghi chú phông XFA nêu Nexus PDF | Có |
| `crates/automation/src/comments.rs` | Tác giả mặc định của ghi chú `Nexus PDF User` (ghi vào PDF) | Có |
| `crates/automation/src/mcp.rs` | `serverInfo.title = "Nexus PDF"`, `websiteUrl` repo fork, INSTRUCTIONS, tool meta `tool_search`/`tool_call`; **`serverInfo.name` giữ `"pdfcraft"`** | Có |
| `crates/automation/src/tools.rs` | Mô tả tool (link_open, doc_remove_marks, xfa, command_list, form_fill) nêu Nexus PDF; `doc_export_office` nêu định dạng "DOCX/PPTX (Office Open XML)", không gọi tên Word/PowerPoint (soát 05/11) | Có |
| `crates/edit/src/images.rs` | Đồng bộ 05/11 (mới ở upstream): lỗi "the image has no Nexus PDF crop to remove" (CLI/MCP/UI). Thẻ nội dung `PdfCraftImageCrop` ghi vào PDF giữ nguyên (khoá định dạng) | Có |
| `crates/optimize/src/samples.rs` | Đồng bộ 05/11 (mới ở upstream): lý do mẫu ảnh "a format Nexus PDF cannot read back yet" | Có |
| `crates/print/src/spool.rs`, `crates/print/src/tests.rs` | Đồng bộ 05/11 (mới ở upstream, #5743): tên/chủ lệnh in macOS khi không biết `JOB_FALLBACK = "NexusPDF"` (giá trị CUPS không có khoảng trắng) thay "PdfCraft"; test theo | Có — tên app qua tham số |
| `crates/ui-egui/tests/it/recent_files.rs`, `crates/ui-egui/tests/it/content.rs` | Đồng bộ 05/11 (test mới của upstream): chữ Home "Files you open in Nexus PDF appear here"/"Nexus PDF works offline"; danh sách phông của Format text ở tiếng Việt bắt đầu bằng Inter ("Inter (Tiếng Việt)") | Đi cùng brand/`nexus_vi.rs` |
| `LICENSES.toml` | Đồng bộ 05/11 (`cargo xtask license-check` mới của upstream): ánh xạ `nexus/assets/LICENSE-CC0.txt` (CC0-1.0) và `assets/licenses/LICENSE-cmap-resources.txt` (BSD-3-Clause, Nexus; upstream nay có `licenses/CMap-LICENSE.txt` riêng); sha256 của `NOTICE` theo dòng Nexus về dữ liệu Unicode của `crates/collate` | Không (bắt buộc theo luật giấy phép) |
| `crates/ui-egui/src/persist/paper.rs` | Đồng bộ 05/11 (mới ở upstream, #5651): Tạo ▸ Trang trắng theo khổ giấy của vùng; Nexus mặc định **A4** khi không đọc được vùng (upstream: Letter) | Có — mặc định qua biến build |
| `crates/ui-egui/src/dialogs/preferences.rs` | Đồng bộ 05/11: ẩn "Check for updates when PdfCraft starts" (mới ở upstream) khi `nexus::UPDATES_THROUGH_INSTALLER` — bản Nexus không bao giờ tự kiểm tra | Có — cờ build |
| `crates/ui-egui/src/lib.rs` (đồng bộ 05/11) | `UPDATE_APP` của upstream (craft-update `App` với icon PdfCraft `include_bytes!` và màu đỏ upstream) thay bằng `pub use nexus::UPDATE_APP` (Nexus PDF, repo fork, `accent` Rose, `developer` SonnyTech; icon PdfCraft không còn biên dịch vào) | Có |
| `crates/automation/src/lib.rs` | `command_list`: nhãn lệnh tĩnh "About PdfCraft" → "About Nexus PDF" (`nexus_label`, không đụng nhãn có tên tài liệu); "Export to Word…"/"Export to PowerPoint…" → "Export to DOCX…"/"Export to PPTX…" | Có |
| `crates/automation/src/pages.rs` | `command_list` gọi `crate::nexus_label` (upstream chuyển `command_list` khỏi `lib.rs`) | Đi cùng `lib.rs` |
| `apps/pdfcraft/src/main.rs` | Tiêu đề cửa sổ/eframe/menu macOS `APP_NAME`, app id `vn.sonnytech.nexus.pdf`, icon cửa sổ từ `nexus/assets/`, thư mục cấu hình/log `NexusPDF` (`nexuspdf` trên Linux), **không di trú/đụng thư mục PrintCraft/PdfCraft** (`NEXUS_KEEPS_UPSTREAM_FOLDERS`), `--version`/tiền tố panic `nexus-pdf`, gợi ý `~/.nexus-pdf-control.json`; test desktop file mới ; đồng bộ 29/10: USAGE `-h` (`nexus-pdf …`), `self_update::finish(&nexus::UPDATE_APP)`, **kiểm tra cập nhật lúc khởi động tắt** (`set_startup_update_check(false)`: không gọi mạng khi người dùng chưa bấm, guard §5); test thư mục eframe và desktop file chuyển sang `apps/pdfcraft/src/tests.rs` | Có |
| `apps/pdfcraft/src/tests.rs` | Test `eframe_settings_folder_is_the_hand_built_one`, `the_desktop_entry_names_the_window_class` đọc `vn.sonnytech.nexus.pdf.desktop` (upstream tách test khỏi `main.rs`) | Đi cùng `main.rs` |
| `apps/pdfcraft/src/settings.rs` | Thư mục XDG `nexuspdf` (+ test) | Có |
| `apps/pdfcraft/src/single_instance.rs` | Socket một phiên bản trong `%LOCALAPPDATA%\NexusPDF` / `$XDG_RUNTIME_DIR/nexuspdf`: **không bao giờ gửi file cho PdfCraft đang chạy** | Có |
| ~~`apps/pdfcraft/src/updates.rs`~~ | Upstream xoá (#4654, thay bằng `craft_update`); patch fork chuyển sang `crates/ui-egui/src/nexus.rs` (`UPDATE_APP`) | — |
| `apps/pdfcraft/build.rs` | Resource Windows: icon Nexus, ProductName/FileDescription Nexus PDF, CompanyName SonnyTech, LegalCopyright (ghi công), OriginalFilename `nexus-pdf.exe` | Có |
| `apps/pdfcraft-cli/build.rs` | Resource Windows của CLI như trên, `nexus-pdf-cli.exe` | Có |
| `apps/pdfcraft-cli/src/main.rs` | USAGE, `--version` (không Discord/getartcraft), tiền tố lỗi `nexus-pdf-cli:`, gợi ý `nexus-pdf --control` | Có — tên binary qua biến build |
| `apps/pdfcraft-cli/src/run.rs` | Gợi ý `nexus-pdf-cli tools`, tiền tố `nexus-pdf-cli:` (upstream tách `main.rs`) | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/src/ui.rs` | Gợi ý `nexus-pdf --control …` | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/edit.rs` | Tiền tố lỗi `nexus-pdf-cli:` | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/help.rs` | USAGE `nexus-pdf-cli …` | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/root_arguments.rs` | Tiền tố lỗi `nexus-pdf-cli:` | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/text.rs` | Tiền tố lỗi `nexus-pdf-cli:` | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/version_resource.rs` | Giá trị VERSIONINFO mới (chỉ chạy trên Windows) | Đi cùng `build.rs` |
| `apps/pdfcraft-cli/tests/it/check.rs` | Tiền tố lỗi `nexus-pdf-cli:` (test mới của upstream) | Đi cùng `main.rs` |
| `crates/ui-egui/src/platform/macos_association.rs` | Mã gói macOS `vn.sonnytech.nexus.pdf` thay mã của upstream | Có — `BUNDLE_ID` |
| `crates/ui-egui/src/tools/comments/state.rs` | Tên tác giả mặc định của bình luận là `nexus::DEFAULT_AUTHOR` | Có — `DEFAULT_AUTHOR` |
| `apps/pdfcraft-cli/tests/it/cpu_override.rs` | Tên lệnh `nexus-pdf-cli` trong test | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/render.rs` | Tiền tố lỗi `nexus-pdf-cli:` (test mới của upstream) | Đi cùng `main.rs` |
| `apps/pdfcraft-cli/tests/it/split.rs` | Tiền tố lỗi `nexus-pdf-cli:` (test mới của upstream) | Đi cùng `main.rs` |
| `apps/pdfcraft/tests/help.rs` | `-h`/`--help` in `Usage: nexus-pdf …`, gợi ý `nexus-pdf-cli`; `--version` in `nexus-pdf …` | Đi cùng `apps/pdfcraft/src/main.rs` |
| `apps/pdfcraft-web/index.html` | `<title>Nexus PDF</title>` | Có |
| `apps/pdfcraft-web/src/main.rs` | Log console lỗi tải file; cảnh báo `?host=parent` (mới ở upstream) | Có |
| `xtask/src/gates.rs` | Gate bundle id ↔ `APP_ID` theo `vn.sonnytech.nexus.pdf` | Đi cùng `main.rs`/plist |
| `packaging/windows/pdfcraft.wxs` | **Đồng bộ 29/10: giữ nguyên bản Nexus** (cùng `installer-ui.wxs`, `package.ps1`, `test-msi.ps1`) — upstream viết lại MSI theo khung `install-policy.wxi`/`install-policy.json` của ArtCraft (cài theo người dùng, thư mục `Programs\ArtCraft\PdfCraft`, khoá `Software\PdfCraft`, Learning Machines LLC); chuyển MSI Nexus sang khung đó là việc nợ. MSI: Name/Manufacturer **SonnyTech**, **UpgradeCode + mọi GUID component mới**, `Program Files\Nexus PDF`, `nexus-pdf.exe`/`nexus-pdf-cli.exe`, ProgId `Sonnytech.NexusPDF.Document`, `Applications\nexus-pdf.exe`, App Paths, `Software\Sonnytech\Nexus PDF\…`, `RegisteredApplications\NexusPDF`, menu chuột phải `NexusPDF.Edit`/`NexusPDF.CreatePdf` ("Edit with Nexus PDF"), shortcut `Nexus PDF.lnk`; ARP: bỏ getartcraft/Discord, About/Update → repo fork; NexusOffice: component `PdfcraftAttribution` (`ATTRIBUTION.md`, GUID tự sinh), thư mục `licenses\` + ComponentGroup `PdfcraftFontLicences` (`<Files Include="$(var.BinDir)\licenses\*">`, có điều kiện `FontLicences`); vòng sửa 2: chú thích — nhóm `FontLicences` phủ mọi văn bản giấy phép bên thứ ba (OFL, Lucide, Foxit, CMap Adobe) | Một phần (biến WiX) |
| `packaging/windows/installer-ui.wxs` | Nhãn checkbox "Edit with Nexus PDF" (các hộp thoại khác dùng `[ProductName]`) | Một phần |
| `packaging/windows/package.ps1` | `NexusPDF-*.msi/.zip`, exe đổi tên `nexus-pdf(-cli).exe`, icon Nexus; chép `ATTRIBUTION.md` vào thư mục stage (MSI) và zip portable; vòng sửa 1: dựng `licenses\` = OFL craft-fonts (`OFL-<family>.txt`) + `assets\fonts\OFL-*.txt` (tên duy nhất không phân biệt hoa thường; ném lỗi khi `CRAFT_FONTS_REQUIRED=1` mà không có OFL), truyền `-d FontLicences=yes|no` cho WiX, zip portable lấy OFL từ `licenses\`; vòng sửa 2: `Add-Licence` thêm `LICENSE-lucide.txt`, `LICENSE-FOXIT.txt`, `LICENSE-cmap-resources.txt` vào `licenses\` (bắt buộc); `FontLicences` nay phủ mọi văn bản giấy phép bên thứ ba (luôn `yes` với Nexus PDF) | Một phần |
| `packaging/windows/test-msi.ps1` | Smoke test MSI theo Manufacturer/khoá/nhãn mới; khẳng định `NOTICE`/`ATTRIBUTION.md` nằm trong `INSTALLFOLDER` và mọi `assets\fonts\OFL-*.txt` có trong `licenses\`; vòng sửa 2: so tên dài (`SHORT|long` → phần sau `|`) cho `INSTALLFOLDER` và `licenses\`, khẳng định thêm `LICENSE-lucide.txt`, `LICENSE-FOXIT.txt`, `LICENSE-cmap-resources.txt` | Đi cùng `pdfcraft.wxs` |
| `packaging/windows/sign.ps1` | Mô tả chữ ký `/d Nexus PDF`, `/du` repo fork | Một phần |
| `packaging/windows/portable.txt` | Hướng dẫn chế độ portable (nằm trong zip) | Không |
| `packaging/windows/security-audit.ps1` | Ví dụ tên file trong trợ giúp script | Không |
| `packaging/macos/Info.plist.in` | `Nexus PDF`, executable/icon `NexusPDF`, bundle id `vn.sonnytech.nexus.pdf`, copyright (ghi công) | Một phần |
| `packaging/macos/Credits.rtf` | About macOS: NexusOffice, ghi công, link fork (bỏ getartcraft/Discord) | Không |
| `packaging/macos/package.sh` | `Nexus PDF.app`, `NexusPDF-*.dmg`, `NexusPDF-cli-*.zip` chứa `nexus-pdf-cli`, icns Nexus, tên volume; không chép `dmg-layout.DS_Store`/nền (gắn tên PdfCraft); `copy_notices` chép `LICENSE-MIT`/`LICENSE-APACHE`/`NOTICE`/`ATTRIBUTION.md` và OFL của font repo vào `Contents/Resources` của app (trước khi ký) | Một phần |
| `packaging/linux/package.sh` | `APP_ID=vn.sonnytech.nexus.pdf`, `/usr/bin/nexus-pdf(-cli)`, `NexusPDF-*`, icon `nexus/assets/hicolor`, maintainer SonnyTech, zsync trỏ fork; model OCR ở `usr/share/nexus-pdf/models` (không đụng `/usr/share/pdfcraft` của gói PdfCraft đã cài); AppImage giữ `usr/share/doc/nexus-pdf` (giấy phép, `NOTICE`, `ATTRIBUTION.md`, OFL) thay vì bỏ ra ngoài | Một phần |
| `packaging/linux/nfpm.yaml` | Gói `nexus-pdf`, vendor SonnyTech, homepage fork, binary, ghi công | Một phần |
| `packaging/env.sh` | `copy_docs` = README/LICENSE/COPYRIGHT tuỳ có + OFL craft-fonts + `copy_notices` mới **bắt buộc** (`LICENSE-MIT`/`LICENSE-APACHE`/`NOTICE` — Apache-2.0 §4(d) — /`ATTRIBUTION.md`, README Nexus trỏ tới) + `assets/fonts/OFL-*.txt` (Inter, JetBrains Mono, Dancing Script nhúng trong binary; báo lỗi khi trùng tên); mọi `cp` có `|| return 1`; `copy_font_licences` báo lỗi khi `CRAFT_FONTS_REQUIRED=1` mà không có OFL. Dùng cho deb/AppImage/tar, zip CLI, zip web (và FreeBSD của upstream); vòng sửa 2: `copy_notices` chép thêm (bắt buộc) `assets/icons/LICENSE-lucide.txt` → `LICENSE-lucide.txt` (ISC + MIT Feather), `vendor/hayro-interpret/assets/LICENSE_FOXIT` → `LICENSE-FOXIT.txt` (font Foxit BSD-3), `assets/licenses/LICENSE-cmap-resources.txt` (CMap Adobe BSD-3) vào thư mục doc/`Contents/Resources`; cập nhật chú thích `copy_font_licences` | Nên PR upstream (gói upstream thiếu ATTRIBUTION.md/OFL của font repo) |
| `packaging/web/package.sh` | Zip `NexusPDF-web-<ver>.zip` | Một phần |
| `packaging/web/README.md` | Được đóng gói thành `HOSTING.md` trong zip web | Không |
| `README.md` | README Nexus PDF ngắn (vi trước, có English), câu ghi công "Nexus PDF được phát triển dựa trên PdfCraft của ArtCraft (MIT/Apache-2.0)" chỉ bằng chữ (không logo/Discord/getartcraft); `copy_docs` đóng gói nó | Không (README của fork) |
| `Cargo.toml` | `[workspace.package] repository` → `https://github.com/sonnytech-vn/pdfcraft` (brand-check `brand-url`; metadata, không code nào đọc `CARGO_PKG_REPOSITORY`) | Có — metadata của fork |
| `ATTRIBUTION.toml` | 14 mục `[[asset]]` cho icon Nexus (`nexus/assets/**`, SonnyTech, CC0-1.0, có sha256), nối vào **cuối file**: mỗi lần đồng bộ upstream mà upstream cũng thêm mục ở cuối sẽ xung đột — giữ **cả hai** phía rồi chạy `cargo xtask assets --write`; + 1 mục `[[asset]]` cho `assets/licenses/LICENSE-cmap-resources.txt` (kind `document`, BSD-3-Clause, có sha256), cũng ở cuối file | Không (bắt buộc theo luật asset) |
| `ATTRIBUTION.md` | Sinh lại bằng `cargo xtask assets --write` | Đi cùng `ATTRIBUTION.toml` |
| `crates/ui-egui/src/theme.rs` | NX-UI (ROADMAP F2.2/F2.4): bảng màu Nexus PDF — app Rose `#F43F5E`, ink `#E11D48` (`APP_INK`, chữ trắng 4.7:1) và `#BE123C` (`APP_INK_DEEP`, chữ accent/hover 6.3:1); nền sáng slate `#F8FAFC`/`#F1F5F9`/`#E9EDF2`, viền `#CBD5E1`/`#E2E8F0`; tối `#0F172A`/`#1E293B`/`#020617`/`#273449`/`#334155`; bỏ xanh dương upstream `#1B63E0`; token mới `accent_hover`, `on_accent`, `info_bg`/`info_icon` (`#EFF6FF`/`#0369A1`, tối `#1E293B`/`#7DD3FC`, không theo accent); `Tokens: PartialEq`, `Tokens::for_context`; màu ngữ nghĩa `SELECTION` `#4F46E5`, `INFO`, `ERROR`, `WARNING`, `SUCCESS` thay bảng Spectrum của Adobe (`#1473E6`, `#D7373F`, `#E68619`, `#2D9D78`); màu chủ đạo người dùng chọn lưu trong bộ nhớ context egui (`set_accent`/`accent`, `with_accent` đẩy sáng/tối tới khi chữ đạt WCAG 4.5:1), `ACCENT_PRESETS` (Chàm, Tím, Bạc hà, Hổ phách, San hô, Da trời), `parse_hex`/`to_hex`, `contrast_ratio`; `apply` dùng `for_context`; test `nexus_palette_tests` | Có — bảng màu qua biến build |
| `crates/ui-egui/src/lib.rs` (thêm) | Trường `PdfCraftApp::accent: Option<Color32>`, `set_accent`; `persist` ghi `"accent": "#RRGGBB"` (không ghi khoá khi là màu app), `restore` đọc lỏng (rác = màu app); `set_option("accent", "#RRGGBB" | "none")` (dòng lệnh, `ui.set`, ví dụ `shot`); `logic()` áp màu qua `theme::set_accent` | Có — màu chủ đạo qua prefs |
| `crates/ui-egui/src/canvas.rs` | Thanh thông báo: `notice_colors` — thông báo thông tin (trường biểu mẫu, bảo mật, đã sửa file, bản chụp, chữ ký hợp lệ) dùng nền/icon trung tính `info_bg`/`info_icon` không theo màu chủ đạo; cảnh báo/lỗi (`triangle-alert`, `circle-x`) giữ nền accent nhạt; test `info_notice_bars_do_not_follow_the_accent` | Có — bảng màu |
| `crates/ui-egui/src/control.rs` | `ui.state` báo `accent` (`"#RRGGBB"` hoặc `null`) | Có |
| `crates/ui-egui/src/appearance.rs` | Preferences › Appearance: hàng màu chủ đạo (`nexus::accent_picker`) dưới hai thẻ chủ đề; hình thu nhỏ chủ đề vẽ bằng `Tokens::for_context` (có màu người dùng chọn) | Có |
| `crates/ui-egui/src/widgets.rs` (thêm) | Nút pill chính: hover `accent_hover`, chữ `on_accent` (upstream hover bằng `accent_text`, ở chế độ tối là màu sáng dưới chữ trắng); thẻ toast/tiến trình đảo màu dùng slate thay xám trung tính | Nên PR upstream (hover tối khó đọc) |
| `crates/ui-egui/src/edit_text_ui.rs` | Khung chọn chữ đang sửa: `theme::SELECTION` thay `#1473E6` (xanh Spectrum) | Có — bảng màu |
| `crates/ui-egui/src/content_ui.rs` | `SELECT_BLUE` → `theme::SELECTION`, `UNDRAWABLE` → `theme::ERROR` | Có — bảng màu |
| `crates/ui-egui/src/zoom_snap.rs` | Khung marquee zoom/snapshot: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/prepare.rs` | Khung chọn trường biểu mẫu: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/link_ui.rs` | Khung liên kết: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/object_ui.rs` | Khung đối tượng: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/camera_ui.rs` | Góc ảnh chụp camera: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/forms_ui.rs` | Viền trường đang focus: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/crop.rs` | Khung cắt trang: `theme::SELECTION` | Có — bảng màu |
| `crates/ui-egui/src/comments.rs` | Khung chọn ghi chú: `theme::SELECTION`; chữ nút Post `on_accent` | Có — bảng màu |
| `crates/ui-egui/src/comments_panel.rs` | Vạch thẻ ghi chú đang chọn: `t.accent` thay `#0165DD`; chữ nút Save `on_accent` | Có — bảng màu |
| `crates/ui-egui/src/sign_ui.rs` (thêm) | Khung vùng ký `theme::SELECTION`; trạng thái chữ ký `INFO`/`ERROR`/`SUCCESS`/`WARNING` thay bộ màu Spectrum | Có — bảng màu |
| `crates/ui-egui/src/combine_ui.rs` | `ERROR`/`WARNING` → `theme::ERROR`/`theme::WARNING`; liên kết "Unlock…" dùng `accent_text` (chữ) thay `accent` (nền) | Có — bảng màu |
| `crates/ui-egui/src/a11y_ui.rs` | `FAILED` → `theme::ERROR` | Có — bảng màu |
| `crates/ui-egui/src/home.rs` (thêm) | Icon file gần đây: `theme::APP_COLOR` (Rose) thay đỏ `#E03E3E` kiểu icon PDF của Acrobat | Có — bảng màu |
| `crates/ui-egui/src/folders_ui.rs` | Icon file trong thư mục: `theme::APP_COLOR` | Có — bảng màu |
| `crates/ui-egui/tests/ui.rs` (thêm) | Test vạch thả tab tìm pixel màu accent của theme thay "xanh dương" | Đi cùng `theme.rs` |
| `crates/ui-egui/tests/editing.rs` | So khung chọn với `theme::SELECTION` thay `#1473E6` | Đi cùng `theme.rs` |
| `crates/ui-egui/src/nexus.rs` (file mới, thêm) | `accent_picker`: hàng "Accent colour/Màu chủ đạo" (Màu ứng dụng, 6 màu gợi sẵn, chọn màu tuỳ ý) gọi `set_option("accent", …)` | — (file mới) |
| `crates/ui-egui/src/lib.rs` (NX-UI.4) | Bố cục kiểu WPS (ROADMAP NexusOffice F1.2/F1.9): trường `wps`, `embedded`, `host` (`nexus_wps::Host`), `wps_tab`, `wps_collapsed`, `backstage`; `eframe::App` gọi `frame_raw_input`/`frame_logic`/`frame_ui` công khai (cửa sổ chủ nhúng app không có `eframe::Frame`); khi `wps` vẽ hàng Tệp + dải lệnh thay thanh chế độ/rail/docking; khi `embedded` không đặt tiêu đề cửa sổ, không vẽ thanh tab tài liệu, không giữ nút đóng cửa sổ (`guard_quit`), không đổi cỡ giao diện; phông cài *cạnh* phông của trình soạn khác và chặn vẽ khi họ phông `medium`/`semibold` bị thay; Ctrl+N hỏi cửa sổ chủ; `set_option` `layout`, `embedded`, `wps-tab` | Có — bố cục là tuỳ chọn (`layout classic`) |
| `crates/ui-egui/src/editing.rs` | Lưu thành qua hộp thoại của cửa sổ chủ (chỉ PDF, `with_pdf_extension`) khi nhúng | Có — chỉ khi có `host.file_dialog` |
| `crates/engine/src/lib.rs` (NX-UI.6) | `Session::reserve_ids_from`: ứng dụng nhúng đánh số tài liệu trong dải riêng (`PdfCraftApp::embed`), hai tab không trùng `DocId` | Có |
| `crates/ui-egui/src/edit_text_ui.rs` | Tách `add_source_fonts` khỏi `install_source_fonts` và ghi pass cài phông, để khi nhúng cài lại phông nhúng của tài liệu đang sửa chữ cùng phông giao diện | Có |
| `crates/ui-egui/src/editing.rs` (NX-UI.6) | `has_unsaved_work` tính cả bình luận đang viết (ô soạn, trả lời, sửa thẻ, ô "Thêm bình luận") | Nên PR upstream |
| `crates/ui-egui/src/editing.rs` (NX-UI.13) | `has_unsaved_work` tách thành `dirty || has_draft(i)` (cùng kết quả); `PdfCraftApp::has_drafts()` công khai: chữ/ô biểu mẫu/nhận xét đang gõ chưa vào tài liệu — NexusOffice không tách tab sang cửa sổ khác khi còn chúng (byte của tài liệu sẽ bỏ sót) | Có — chỉ cửa sổ chủ gọi |
| `crates/ui-egui/src/recovery.rs`, `crates/engine/src/lib.rs` (NX-UI.13) | Chuyển tài liệu chưa lưu sang cửa sổ NexusOffice khác (F1.6 T1): `recovery_copies_written()` (mọi tài liệu chưa lưu có bản khôi phục trên đĩa — kiểm có tồn tại, không kiểm mới nhất), `drop_recovery_copies()` (tài liệu đã sang cửa sổ khác: xoá bản ở đây, không ghi lại), `become_unsaved_copy(name)` + `Session::detach_from_file` (cửa sổ kia giữ tệp: tài liệu thành bản sao chưa lưu, không đường dẫn, bản khôi phục ghi lại không còn đường dẫn). Test `a_document_moved_to_another_window_moves_its_recovery_copy` | Có — chỉ cửa sổ chủ gọi |
| `crates/ui-egui/src/pickers.rs` | `ask_host`: chờ câu trả lời hộp thoại của cửa sổ chủ như một bộ chọn tệp gốc | Có |
| `crates/ui-egui/src/create_ui.rs` | `create.blank` khi nhúng: cửa sổ chủ mở PDF mới ở tab riêng | Có |
| `crates/ui-egui/src/theme.rs` (NX-UI.4) | `install_fonts_beside`, `fonts_installed` (nhúng chung cửa sổ với Nexus Docs/Sheet) | Có |
| ~~`crates/ui-egui/src/i18n/vi.tsv`~~ → `crates/ui-egui/src/i18n/nexus_catalog.rs` (file mới) | Upstream xoá mọi `i18n/*.tsv` (đồng bộ 05/11, bản dịch ở `storytold/craft-i18n`). Bản dịch riêng của Nexus nằm trong bảng phủ `nexus_catalog::ROWS`, tra trước catalog vi của craft-i18n: "Save changes?" → "Lưu thay đổi?" như Nexus Docs/Sheet; "Less"/"Subscript"/"Superscript" (`pdfcraft.tsv` của craft-i18n để tiếng Anh); chữ giao diện upstream mới mà craft-i18n `575cfde` chưa dịch. Nhãn riêng của bố cục WPS vẫn ở `NEXUS_VI` (`nexus_wps.rs`) | Không (bản dịch của fork) |
| `crates/engine/src/lib.rs` (NX-UI.7) | `reserve_ids_from` trả `Result` và từ chối dải quá nửa `u64`; `commit_open` cộng bão hoà (`next_id` không tràn); `Session::open_unsaved(name, path, bytes)`: tài liệu chưa lưu giữ tệp gốc (`open_new` gọi nó) | Có |
| `crates/ui-egui/src/nexus_wps.rs` (NX-UI.7) | Tài liệu giao cho tab khác (`AdoptedDocument`) mang theo tệp gốc và khoá bản khôi phục (bản khôi phục không bị xoá khi giao; `open_adopted` ghi lại ngay dưới cùng khoá); tài liệu không giao được thì ở lại, báo một lần | Có |
| `crates/ui-egui/src/editing.rs` (NX-UI.7) | Thẻ bình luận đang sửa chỉ tính là chưa lưu khi chữ khác nội dung cũ | Nên PR upstream |
| `crates/ui-egui/src/nexus_wps.rs` (`restyle`), `edit_text_ui.rs` (NX-UI.7) | Khung bỏ qua khi cài lại phông (nhúng) giữ bàn phím cho ô sửa chữ (`LineEditor::keep_focus`), không áp dụng sửa đổi sau lưng người dùng | Có |
| `crates/ui-egui/src/nexus_wps.rs` (NX-UI.8) | Tài liệu phải nhập mật khẩu mới mở được (tài liệu khôi phục đã mã hoá) thì giữ lại ở tab nguồn, không giao đi rồi biến mất (`stray_bytes` thử mở lại); tài liệu giữ lại có thanh "Cũng mở trong tab này" để chuyển qua lại, lưu hoặc đóng; thông báo "Không chuyển được … sang tab riêng"; tab ẩn vẫn chờ tài liệu đang mở và giao đi (`background_frame`), `handing_over` | Có |
| `crates/ui-egui/src/editing.rs` (NX-UI.8) | Lưu (cả nút Lưu trong hộp "Lưu thay đổi?" khi đóng) áp dụng đoạn đang mở trong ô sửa chữ trước (`apply_open_text_edit`) | Nên PR upstream |
| `crates/ui-egui/src/editing.rs` (NX-UI.9) | Đoạn đang sửa không áp dụng được thì giữ nguyên ô sửa chữ với bản nháp, dừng Lưu và báo (trước đó bản nháp mất mà vẫn lưu) | Nên PR upstream |
| `crates/ui-egui/src/nexus_wps.rs` (NX-UI.9) | `stray_bytes` chỉ mở lại để thử khi tài liệu có mã hoá (bỏ một lần phân tích cả tệp trên luồng giao diện); lý do không giao được nói bằng ngôn ngữ giao diện, lý do tiếng Anh của engine ghi vào log | Có |
| `crates/ui-egui/src/nexus_wps.rs`, `lib.rs` (NX-UI.9) | Tài liệu giao cho host ở lại tab nguồn (ẩn, `nexus_handed`) tới khi host trả lời `adoption_answered`: mở được thì đóng ở đây, không mở được thì giữ lại (`nexus_kept`) và báo; `AdoptedDocument::source` | Có |
| `crates/ui-egui/src/editing.rs` (NX-UI.9) | Lưu dừng vì đoạn đang sửa không áp dụng được thì ghi lý do của engine vào log | Nên PR upstream |
| `crates/ui-egui/src/nexus_wps.rs`, `recovery.rs`, `lib.rs`, `crates/engine/src/lib.rs` (NX-UI.9) | Host trả lời `Ok` muộn (sau `HANDOVER_FRAMES` khung, khi tài liệu đã được giữ lại): ghi cảnh báo vào log; tài liệu giữ lại chưa sửa gì từ lúc giao thì đóng ở đây (tab mới đã có nó, bản khôi phục là của tab mới), đã sửa thì giữ cả hai và cho bản ở đây khoá khôi phục riêng, ghi ngay (`Session::snapshot_again`); tài liệu `AdoptDocumentFn` ghi rõ host phải trả lời trong cùng khung | Có |
| `apps/pdfcraft/src/main.rs` (NX-UI.5) | Nexus PDF mở ở bố cục WPS (`--layout classic` để về bố cục upstream) | Có |
| `apps/pdfcraft-web/src/main.rs` (NX-UI.5) | Bản web cũng dùng bố cục WPS | Có |
| `crates/ui-egui/src/nexus_save_prompt.rs` | File mới, giống hệt ở 4 fork: hộp «Lưu thay đổi?» chung của NexusOffice khi chạy nhúng (quyết định Tech Lead 2026-10-25) — tiêu đề «Lưu thay đổi?», câu «Lưu thay đổi của “<tên>” trước khi đóng?», nút Lưu (màu chủ đạo) · Không lưu · Hủy căn phải, Enter = Lưu (nút đang có tiêu điểm), Esc = Hủy, tiêu điểm bắt đầu ở Lưu, modal trên tab (làm mờ tab, chặn chuột/phím bên dưới); số đo theo DESIGN_SYSTEM.md §3 (bo góc hộp 12, nút 6, lề 20, nút tối thiểu 88×32, tiêu đề 22, chữ 13), màu thẻ theo §2.4 (nền, viền, chữ giống nhau ở mọi app; chỉ nút Lưu theo màu chủ đạo); Tab/Shift+Tab chỉ đi qua ba nút theo thứ tự đọc; AccessKit: thẻ là `Dialog` mang tên «Lưu thay đổi?» | — (file mới) |
| `crates/ui-egui/src/dialogs.rs`, `crates/ui-egui/src/lib.rs` (thêm) | NX-UI.12: khi `app.embedded`, «Save changes?» vẽ bằng `nexus_save_prompt` (trả lời qua `resolve_close` như upstream); phím của hộp vẫn đọc trước khung vẽ (`shortcuts`), Enter theo nút đang có tiêu điểm (`dialogs::embedded_enter`); trường `PdfCraftApp::drawn_in` (vùng tab). Không nhúng giữ nguyên hộp upstream. Test `nexus_save_prompt_tests.rs` (file mới) | Có — cờ nhúng |

### GUID WiX mới (Nexus PDF riêng, không dùng chung với PdfCraft hay app Nexus khác)

| Mục | GUID cũ (upstream PdfCraft) | GUID mới (Nexus PDF) |
|---|---|---|
| UpgradeCode (cả Upgrade Id OnlyDetect) | `EA00C367-7270-4C50-9D8B-A7A5C88AD27F` | `CA922A7F-167E-414E-86E2-875DF949BBFC` |
| Component `PdfcraftApp` | `E724C1C6-091F-4E21-A685-80D089FDBE21` | `D114091A-AEAF-481B-B7B9-638670FF14E1` |
| Component `PdfcraftStartMenuShortcut` | `DC028192-C233-4F99-9A77-ED458C60DF26` | `24AF82A2-A27C-4817-95DF-C779227B63A8` |
| Component `PdfcraftDesktopShortcut` | `F6948627-32AB-4D78-8865-0FDF417CE442` | `0F36E294-1953-45F5-A36C-364A78A9FAB7` |
| Component `PdfcraftPdfContextMenu` | `439F084F-657D-4AC2-A4CC-F099C518D71F` | `794DEC2C-BC7B-4D7B-8DAA-3D840BC8BD81` |
| Component `PdfcraftImageContextMenu` | `1B783BF3-12DF-4588-AF80-E2CEA8BC1E5A` | `F289E511-669D-4966-B3E3-77A920CAC254` |
| Component `PdfcraftCli`, licence/NOTICE components, models | (tự sinh theo đường dẫn) | tự sinh — thư mục cài `Nexus PDF` và tên file đã khác |
| Component `PdfcraftAttribution`, ComponentGroup `PdfcraftFontLicences` (mỗi file trong `licenses\` một component) | (không có ở upstream) | tự sinh — `ATTRIBUTION.md` và OFL của font nhúng |

Sinh bằng `python3 -c "import uuid; print(str(uuid.uuid4()).upper())"` ngày 2026-10-17 (container không
có `uuidgen`). Khác upstream và khác wordcraft (`B8F9CA5A…`), gridcraft (`AD43085E…`), deckcraft (`96D068F9…`).

### File mới (không tính là patch)
`crates/engine/src/nexus.rs`, `crates/ui-egui/src/i18n/brand.rs`, `crates/ui-egui/src/nexus.rs`,
`crates/ui-egui/src/nexus_wps.rs` (bố cục WPS, móc cho cửa sổ chủ, test kittest), `crates/ui-egui/src/nexus_backstage.rs` (trang Tệp sáng), `crates/ui-egui/tests/nexus_embed.rs` (nhúng: phông của trình sửa chữ, hai ứng dụng một cửa sổ, bình luận dở),
`crates/fonts/src/subset.rs`, `crates/fonts/src/unicode_face.rs`, `crates/render/src/nexus_dates.rs`, `crates/ui-egui/src/nexus_vi.rs`, `crates/automation/tests/nexus_vi_text.rs`, `crates/ui-egui/tests/nexus_vi_text.rs` (đợt QC 1: chữ Việt trong PDF, mặc định tiếng Việt),
`crates/automation/tests/nexus_brand.rs` (Producer, tác giả mặc định, `/Prop_Build` chữ ký, nhãn lệnh,
mô tả tool, `serverInfo`), `apps/pdfcraft-cli/tests/nexus_brand.rs` (USAGE/`--version`/tiền tố lỗi/lỗi
file rác), `packaging/linux/vn.sonnytech.nexus.pdf.desktop`, `packaging/linux/vn.sonnytech.nexus.pdf.metainfo.xml.in`
(MIME dùng lại file upstream `ai.storyteller.pdfcraft.mime.xml`, cài dưới tên APP_ID), `nexus/assets/*`
(logo tạm `nexus-pdf.svg` + PNG/ICO/ICNS/hicolor sinh bằng `nexus/assets/render-icons.py`, `LICENSE-CC0.txt`).
`assets/licenses/LICENSE-cmap-resources.txt` (vòng sửa 2): giấy phép BSD-3-Clause của tài nguyên CMap Adobe mà hayro-cmap 0.1.0 biên dịch vào (`assets/cmaps.brotli`), chép nguyên văn từ `assets/LICENSE.txt` của crate (checksum khớp Cargo.lock) kèm đoạn đầu mô tả; đóng gói thành `LICENSE-cmap-resources.txt` ở mọi gói.

## File khác

| File | Lý do | Thay được bằng white-label? |
|---|---|---|
| ~~`deny.toml`~~ | RUSTSEC-2026-0370/0371/0372: **đã có ở upstream, bỏ patch** (đồng bộ 29/10) | — |
| `.github/workflows/sonarcloud.yml` | Đồng bộ 29/10: `if: github.repository == 'storytold/pdfcraft'` — workflow upstream chạy trên PR và chuyển **mọi secret của fork** (`secrets: inherit`) cho `storytold/craft-common-actions/...@main` (không ghim); trên fork không chạy | Không (an toàn bí mật) |
| `crates/fonts/src/lib.rs`, `crates/fonts/Cargo.toml` | QC-PDF-01/02: khai báo module mới `subset` (cắt font TrueType giữ GID) và `unicode_face` (Inter nhúng tập con, Type 0/CIDFontType2 + ToUnicode); thêm `icu_normalizer` (đã có trong cây qua idna/boa) để vẽ dạng NFC | Không — nên gửi upstream (Latin mở rộng/Hy Lạp/Kirin cũng cần) |
| `crates/edit/src/{lib,marks,place,apply,tests}.rs`, `crates/edit/src/added/{types,layout,draw,store}.rs`, `crates/edit/src/text/rewrite.rs`, `crates/edit/src/text_regions/styled.rs` (upstream tách module; đồng bộ 30/10) | QC-PDF-01/02: Thêm văn bản, Hình mờ, Đầu/chân trang, số Bates vẽ chữ ngoài WinAnsi bằng tập con Inter thay vì từ chối; họ phông `Family::Inter`; trường `family` của `HeaderFooter`/`Watermark`; Edit text không bao giờ ghi "Inter" làm phông chuẩn (`std_family`); test cũ Hy Lạp/Kirin đổi sang CJK/Hebrew | Không — nên gửi upstream |
| `crates/automation/src/content.rs`, `crates/automation/src/documents.rs`, `crates/automation/src/tools.rs` | QC-PDF-01/02: tham số `font` (`inter`) cho `page_add_text`/`content_update`/`doc_header_footer`/`doc_watermark`, mô tả tool | Không |
| `crates/engine/src/comments.rs`, `crates/render/src/lib.rs`, `crates/render/src/inspect/annotations.rs`, `crates/render/Cargo.toml` | QC-PDF-04: danh sách bình luận đổi ngày PDF sang giờ máy (`crates/render/src/nexus_dates.rs` mới; thêm `chrono` cho render, ngoài wasm, đã có trong cây qua lopdf) | Không — nên gửi upstream |
| `crates/ui-egui/src/lib.rs`, `panels/{format_text_ui,edit,tools,all_tools_ui,pages}.rs`, `canvas.rs`, `dialogs/{marks_ui,pageboxes}.rs`, `tools/comments/{state,menu}.rs`, `panels/comments_panel.rs`, `comment_props.rs`, `editing.rs` (upstream tách module; đồng bộ 30/10) | Đợt QC 1 (QC-PDF-01..12): chọn phông thật (Inter mặc định khi giao diện tiếng Việt, `nexus_vi.rs` mới), cm/ngày dd/mm/yyyy/dấu phẩy thập phân trong hộp Đầu/chân trang, Hình mờ, Khung trang; giờ bình luận dd/MM/yyyy giờ máy; tác giả mặc định "Nexus PDF User" thay "Guest"; bỏ mã cột mốc "M7"; chữ mặc định dịch được ("MẬT", "Không tên"); tab ribbon chỉ thu khi bấm đúp; menu chuột phải có Xoay/Chọn tất cả/Chèn trang; mô tả thẻ Tệp có "…"; ô số trang có tên trợ năng; chuỗi mới nằm trong bảng `NEXUS_VI` (không sửa catalog) | Một phần (đơn vị/ngày theo ngôn ngữ nên gửi upstream) |
| `crates/edit/src/text.rs`, `crates/edit/src/text/editor.rs`, `crates/engine/src/edit.rs`, `crates/engine/src/edit/{run,labels}.rs`, `crates/engine/tests/it/main.rs`, `crates/ui-egui/src/{editing,lib,i18n,nexus_wps}.rs` ("giữ đúng phông", 03/11) | `register_installed_font` / `Edit::RegisterInstalledFont`: nạp phông **người dùng đã cài trên máy** vào trang (kiểm `fsType` và cấu trúc như `validate`, không đòi tuyên bố giấy phép mở như `register_text_font`), để đoạn sửa giữ đúng mặt chữ khi subset thiếu chữ mới. Hook `Host::installed_font` (`nexus_installed_font.rs`, file mới): khi một sửa đoạn gõ chữ đoạn đó chưa có, hỏi host bản cài của cùng mặt chữ, nạp rồi viết đoạn bằng nó; không có host thì không đổi gì. `edit_label` tra bảng `NEXUS_VI` trước catalog ("Load installed font" → "Tải phông cài trên máy"). Test: `engine/tests/it/nexus_installed_font.rs`, `ui-egui/src/nexus_installed_font.rs` | Có - hook nguồn phông; chính sách chọn phông nằm ở host |
| `crates/engine/src/session.rs` (`mod nexus_steps`, file mới `session/nexus_steps.rs`), `crates/ui-egui/src/{editing,nexus_installed_font,nexus_wps}.rs` (soát 05/11) | Phông host đưa phải đúng mặt chữ của đoạn (tên PostScript, tên đầy đủ, hoặc họ + kiểu, so như `face_key`) và có đủ chữ mới, không thì không dùng; "Tải phông cài trên máy" và "Sửa chữ" là một bước hoàn tác (`Session::nexus_join_last_steps`), sửa thất bại thì phông vừa nạp bị gỡ, không để lại Làm lại (`nexus_discard_last_step`). Test `an_installed_font_of_another_face_is_not_used`, `one_undo_takes_back_the_edit_and_the_font_it_loaded`, `the_same_face_by_its_own_names` | Có - cùng hook |
| `crates/engine/src/session/save.rs` | Lưu thay thế/khôi phục: `detach_from_file` (tài liệu thôi là của file khi cửa sổ khác giữ file) và `snapshot_due` để ảnh khôi phục kế tiếp ghi trạng thái đó (hợp nhất `nx/detach-hooks`, #18) | Không (hành vi riêng của Nexus) |
| `crates/engine/src/session/view.rs` | `open_unsaved`: mở tài liệu chưa lưu nhưng giữ đường dẫn file, cho việc chuyển tab giữa các app Nexus (hợp nhất `nx/ui-nexus-look`, #14) | Không |
| `crates/ui-egui/src/app/keys.rs`, `dialogs/prompts.rs` | Hộp "Lưu thay đổi?" nhúng tự dời tiêu điểm: Enter trả lời bằng nút đang chọn (`embedded_prompt_key`), Esc huỷ (hợp nhất `nx/save-prompt`, #16) | Không |
| `crates/ui-egui/src/editing/save.rs` | Lưu áp bản nháp đoạn đang sửa trước khi ghi (lỗi thì dừng và báo), và dùng hộp thoại file của host khi nhúng (`nx/pdf-tab-followup`, #15) | Không |
| `crates/ui-egui/src/canvas/bars.rs`, `tools/comments/composer.rs`, `tools/field_table_ui.rs`, `tools/sign_ui/dialog.rs` | Bảng màu Nexus: thanh thông báo dùng màu thông tin trung tính (`notice_colors`); nút Post, màu chọn của bảng trường và màu lỗi lấy từ `theme::{on_accent, SELECTION, ERROR}` thay màu cứng (hợp nhất `nx/ui-nexus-look`, #14) | Không |
| `crates/ui-egui/tests/it/{document_links,forms,javascript}.rs` | Test chạy script bật JavaScript trước (`set_javascript(true)`), vì bản Nexus mặc định tắt (N-04) | Không |

## Rà soát gọi mạng và chuỗi ghi vào file (guard §5)
- Không telemetry/crash report. Kiểm tra cập nhật chỉ khi người dùng bấm Help ▸ Check for updates →
  `api.github.com/repos/nhdai111983/pdfcraft/releases/latest` (fork), không còn gọi storytold.
- Link app tự mở: chỉ repo fork (Help ▸ Nexus PDF on GitHub, About, Home). Discord/getartcraft đã bỏ
  khỏi app, CLI, MCP, MSI (ARP), macOS Credits, metainfo, README.
- Chuỗi ghi vào file người dùng: Producer PDF mới, tác giả mặc định ghi chú (MCP/run), `/Prop_Build`
  của chữ ký và dấu thời gian, mô tả ICC sRGB (PDF/A), họ phông Type 3 chữ trộn script, `<title>`
  trang in web. Không đổi: dấu `%PdfCraft` trong luồng nội dung (khoá định dạng, vô hình).
- Dependency git `storytold/craft-libs` chỉ là nguồn build (mirror T5/§4.8).

## Đồng bộ upstream 2026-10-29 (egui 0.37)

- **Đã có ở upstream, bỏ patch:** `deny.toml` (RUSTSEC-2026-0370/0371/0372 — upstream tự bỏ qua);
  `Cargo.lock` bump `rustls-webpki` 0.103.16 / `webpki-root-certs` 1.0.10 (RUSTSEC-2026-0382/0383 —
  upstream đã ở đúng phiên bản).
- **Patch không phải thương hiệu vẫn giữ:** JavaScript mặc định tắt (N-04, VI-PDF-022:
  `crates/engine/src/js.rs`, `session.rs`, `session/editing.rs`, `open.rs`, test bật JS tường minh,
  `parity/acrobat-features.toml`); xếp thứ tự tiếng Việt cho Comments (`crates/collate`, mới ở fork,
  `crates/ui-egui/src/panels/comments_panel.rs` — upstream đổi bộ lọc sang `Annotation::is_comment()`,
  nexus theo).
- **Upstream mới, đã chặn/brand:** `craft_update` (lời nhắc cập nhật lúc khởi động + tự cập nhật,
  #4654) **tắt hẳn** trong bản Nexus (`nexus::UPDATES_THROUGH_INSTALLER`; Help ▸ Check for updates báo
  cập nhật qua trình cài đặt NexusOffice, en/vi); `sonarcloud.yml` chỉ chạy ở `storytold/pdfcraft`
  (không chuyển secret của fork); menu craft-menu (`menus.rs`).
- **patch-count:** sau đồng bộ `branding=89 other=17` (trước: 72/13). `other` vượt ngân sách 15 của
  nexus-ci vì upstream thêm test chạy script (JS mặc định tắt phải bật trong từng test: engine,
  automation, UI) và `sonarcloud.yml`. Cần Henry quyết: nâng ngân sách, hoặc gửi PR upstream cho một
  tuỳ chọn "JavaScript mặc định" để bỏ patch JS-off.
- **Nợ mới:** (1–2) nếu có lúc bật lại `craft_update`: lời nhắc của nó là tiếng Anh cứng trong
  craft-libs, và nó tìm tài sản tên `nexus-pdf-<ver>-…` trong khi bản phát hành Nexus đặt `NexusPDF-*`;
  (3) file mới của upstream `packaging/windows/{install-policy.wxi,install-policy.json,
  check-install-policy.ps1,test-install-policy.ps1,font-notices.ps1,test-font-notices.ps1,
  INSTALLATION.md}` chưa dùng trong MSI Nexus và còn tên ArtCraft/PdfCraft; (4) upstream vá egui/winit
  bằng fork `storytold/egui` rev `6d518fc…` (`[patch.crates-io]`): bộ NexusOffice dùng chung một
  egui nên `nexus-suite` phải dùng cùng patch khi lên 0.37.

## Đồng bộ upstream 2026-11-05

- 893 commit upstream (`419b267ee`, bản 0.18.1). egui/winit giữ rev `6d518fc7`/`a517b384`
  (`[patch.crates-io]` từ `storytold/egui`, `storytold/winit`); craft-libs `787a7a0f` (mirror
  `nhdai111983/craft-libs` có rev này); craft-i18n `575cfdef` (`craft-i18n.rev`).
- **Catalog sang craft-i18n:** upstream xoá `crates/ui-egui/src/i18n/*.tsv` và `catalog.rs`; bản dịch
  nhúng lúc build từ `CRAFT_I18N_DIR` (checkout ở `craft-i18n.rev`; không có thì chỉ tiếng Anh, và
  `Lang::from_code("vi")` là `None`). `nexus-ci` lấy craft-i18n theo `craft-i18n.rev`; `nexus-release`
  đặt `CRAFT_I18N_REQUIRED=1` ở cả bốn job build. Brand chuyển từ lúc nạp catalog sang đường tra
  (`i18n.rs`, `brand::branded`). `vi.tsv` của Nexus (2798 khoá) so với `pdfcraft.tsv` + `common.tsv`
  của craft-i18n `575cfde`: (a) 2789 giống hệt — bỏ; (b) 5 vào bảng phủ `i18n/nexus_catalog.rs`
  (2 cách nói của Nexus "Lưu thay đổi…", 3 khoá mà `pdfcraft.tsv` để tiếng Anh đè `common.tsv`:
  Less/Subscript/Superscript); (c) 4 khoá không còn trong code (hộp kiểm tra cập nhật cũ của Nexus,
  thay bằng `installer_dialog`) — bỏ. Thêm 56 chuỗi giao diện upstream mà vi của craft-i18n chưa có
  (35 mới ở đợt này, số còn lại cũ hơn) vào bảng phủ: tổng 61 dòng (5 + 56). Test `nexus_catalog::tests` (khi có `CRAFT_I18N_DIR`).
- **Nhãn gọi tên Excel** trong `pdfcraft.tsv` của craft-i18n ("Export to Excel…", "values Excel can
  compute with", "Word, PowerPoint and Excel (converted to PDF)") → XLSX / "bảng tính" (`brand.rs`
  `VENDOR_FREE`, en và vi). Khoá upstream nêu PdfCraft mà chưa catalog nào có ("Check for updates when
  PdfCraft starts") vẫn brand (`brand::UNCATALOGUED_KEYS`).
- **Upstream mới, đã chặn/brand:** `CheckResultDialog` của craft-update (Help ▸ Check for updates) →
  hộp báo trình cài đặt NexusOffice; tuỳ chọn "Check for updates when PdfCraft starts" ẩn; `UPDATE_APP`
  với icon PdfCraft → Nexus; thông điệp engine mới nêu PdfCraft (cắt ảnh, mẫu ảnh tối ưu, tên lệnh in
  macOS, mô tả tool `image_edit`) → Nexus PDF; khổ giấy trang trắng theo vùng → A4 khi không rõ vùng.
- **Mạng:** không có lời gọi ra ngoài mới tự chạy. Gói Flatpak/OCI mới của upstream
  (`packaging/linux/flatpak*`, đẩy GHCR) không nằm trong `nexus-release` (allowlist có lý do).
- **brand-allowlist:** bỏ mục 34 catalog `.tsv` (đã xoá); thêm chú thích "PdfCraft patch" trong
  `vendor/hayro-jbig2`, `vendor/hayro-syntax`; chú thích Rust ở các file upstream mới; test
  `i18n/tests.rs`, `i18n/nexus_catalog.rs`; gói Flatpak/OCI; URL craft-i18n trong test
  `apps/pdfcraft/src/tests.rs`.
- **patch-count:** trước `branding=93 other=83` (176), sau `branding=100 other=83` (183; `git diff --name-only --diff-filter=M upstream/main...HEAD` ở `419b267ee` cũng ra 183), dưới ngân sách 200.

## Đồng bộ upstream 2026-11-14

- 2067 commit upstream (`803499007`, bản 0.21.1) kể từ đồng bộ 05/11. craft-libs `787a7a0f`, `6e03f65b`,
  `60ede999` (mirror `nhdai111983/craft-libs` có cả ba); craft-i18n giữ `575cfdef`. `Cargo.lock` lấy của
  upstream, chỉ thêm các gói của `crates/collate` (`pdfcraft-collate`, `icu_collator`, dữ liệu ICU test).
- **50 file xung đột**, giải theo các quy tắc:
  - **Chữ không theo WinAnsi trong dấu trang (đầu/chân trang, watermark):** upstream thêm mặt chữ Thái
    (`MarkText`, `thai_width`), Nexus đã có mặt chữ Unicode Inter (`needs_unicode`, `unicode_face`).
    Ghép: dấu trang dùng Inter khi chọn Inter hoặc có ký tự ngoài WinAnsi **mà không phải chữ Thái**;
    còn lại đi đường của upstream (chữ chuẩn + mặt Thái). `first_undrawable` theo đúng đường được vẽ
    (`crates/edit/src/{marks,apply}.rs`). Watermark vẫn theo họ phông Nexus (Times/Courier), không ép Helvetica.
  - **Chữ thêm vào trang (`added/draw.rs`):** dựng Type 3 theo `ShapedFonts` của upstream (đã chuyển vào
    `pdfcraft_fonts::shaped_text`); `draw_unicode` của Nexus giữ, tô bằng `fill_op()` để chữ Việt cũng
    nhận màu xám/CMYK mới của upstream. Tên họ phông dựng sẵn: "Nexus PDF Shaped Text".
  - **JavaScript mặc định tắt:** upstream đổi trường thành `js_off` (mặc định bật). Giữ `js_off` của upstream ở
    mọi chỗ và để `Session::new` đặt `js_off: true` (`session/view.rs`); `javascript()` đọc `!js_off`;
    test `javascript_is_off_by_default` giữ.
  - **Khung chạy mỗi khung hình:** upstream thêm lưới an toàn bắt panic (`guarded_frame`). `frame_logic`/
    `frame_ui` công khai của Nexus (host nhúng gọi) nay đi qua cùng lưới đó; khi nhúng không chặn lệnh đóng
    của host sau panic (`close_after_panic` chỉ khi không nhúng).
  - **OCR:** upstream dời `Models` sang `ocr/src/ocrs.rs`; đường `../share/nexus-pdf/models` của gói Linux
    Nexus áp lại ở đó.
  - **MSI Windows:** như 29/10, giữ nguyên bản Nexus (`pdfcraft.wxs`, `installer-ui.wxs`, `test-msi.ps1`).
    Upstream nay cài theo người dùng hoặc máy, chọn thư mục, thêm "Combine files" vào menu chuột phải và
    bỏ icon trên shortcut (để ghim taskbar không mất icon sau cập nhật) — **nợ**: bản vá cuối là lỗi thật
    với Nexus, nên chuyển khi đưa MSI Nexus sang khung `install-policy.wxi`.
  - **Bản di động (`portable.txt`):** thêm mục hướng dẫn đăng ký với "Open with" của upstream, đổi tên Nexus.
  - **Giấy phép:** `NOTICE` giữ cả dòng dữ liệu Unicode của `crates/collate` (Nexus) và ICU4X segmenter (upstream);
    sha256 của `NOTICE` trong `LICENSES.toml` tính lại; `ATTRIBUTION.toml` giữ mục icon Nexus, `ATTRIBUTION.md`
    sinh lại (`cargo xtask assets --write`: 273 tài sản). Upstream thêm `Unicode-3.0` vào allowlist giấy phép.
- **Upstream mới, đã brand:** cảnh báo log khi khởi động lại không có biến môi trường; console của bản web;
  thông điệp engine (chú thích nhập không có hình dạng, form quá nhiều trường khi ký); mô tả tool MCP
  (annotation, sign_list, header/footer, watermark, fill & sign); thư mục từ điển OCR theo `nexus::SETTINGS_DIR`;
  khung chọn vùng chụp dùng `theme::SELECTION`; test canvas khẳng định "Nexus PDF can read".
- **brand-allowlist:** mục mới cho chú thích ở file upstream mới, `tl!` ở `standards_ui.rs`/`script_dialog.rs`,
  khoá catalog xuống dòng ở `canvas/bars.rs`, dữ liệu test, và hai khoá định dạng ghi vào file (CMap của lớp
  chữ OCR, namespace XFDF) giữ như upstream để tệp hai bên đọc được của nhau.
- **Test của upstream chạy JavaScript:** vì bản Nexus tắt JavaScript mặc định, 91 test mới/đổi của upstream
  (engine, automation) bật nó trước khi chạy: trong crate engine qua `Session::new_scripted()` (`#[cfg(test)]`,
  JavaScript bật như `Session::new` của upstream), ở test tích hợp qua `set_javascript(true)` hoặc tool
  `js_enabled`. Đó là lý do 8 file test mới nằm trong `other`.
- **patch-count:** trước `branding=100 other=83`, sau `branding=105 other=91`; giới hạn 200 của `nexus-ci` tính
  trên `other`, nên còn dư. Cách gỡ bớt về lâu dài: đề xuất upstream một cờ build cho mặc định JavaScript.

## Việc còn nợ (đã allowlist có lý do, hoặc không bị brand-check bắt)
- Đề xuất PR upstream (white-label): `APP_NAME`/`SETTINGS_DIR`/`APP_ID`/URL lấy từ biến build
  (`PDFCRAFT_APP_NAME`…) và placeholder `{app}` trong catalog → bỏ phần lớn patch ở trên.
- `docs/brand/` (logo ArtCraft) vẫn nằm trong repo (không còn được biên dịch hay đóng gói); xoá khỏi
  fork cần sửa `ATTRIBUTION.toml`/`xtask assets` — để Henry quyết.
- Icon tài liệu PDF Windows (`assets/app-icon/pdfcraft-document.ico`, MIT/Apache, không có chữ PdfCraft)
  vẫn của upstream.
- Log: dòng info Wayland trong `apps/pdfcraft/src/decorations.rs` vẫn nói PdfCraft (chỉ trong file log).
- **NỢ — gói FreeBSD và Flatpak** (ngoài phạm vi T12): `packaging/freebsd/package.sh` và
  `packaging/linux/flatpak*` (manifest `ai.storyteller.pdfcraft.bundle.yml`, `flatpak-bundle.sh`) chưa đổi:
  vẫn app id/tên PdfCraft và model ở `share/pdfcraft/models` (app vẫn tìm được vì `Models::dirs_beside_exe`
  giữ đường dẫn upstream). Chưa phát hành (workflow freebsd tắt, Flatpak không nằm trong release Nexus).
  Cần đổi app id, tên, icon và thư mục model trước khi bật.
- `packaging/icons.sh` và file `packaging/linux/ai.storyteller.pdfcraft.*` (MIME rỗng, cài dưới tên
  `vn.sonnytech.nexus.pdf.xml`, nên không đụng file của gói PdfCraft) chưa đổi.
- DMG macOS: layout/nền gắn tên PdfCraft → DMG Nexus mở với layout mặc định; sinh lại trên macOS (Task 12).
- Công cụ dev `cargo xtask` (screenshots, demo-pdf, macos-integration) và `parity/` vẫn nói PdfCraft.
