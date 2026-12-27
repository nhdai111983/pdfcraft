//! NexusOffice: Sign with a Digital ID ▸ Add a timestamp: a server's signed word on when the
//! document was signed, so the signature can be checked after its certificate runs out.

use std::sync::Arc;

use pdfcraft_engine::DocId;
use pdfcraft_engine::sign::{DigitalId, SignOptions};

use crate::{PdfCraftApp, widgets};

/// Servers anyone may use, by name. The hash of the signature goes to the one chosen, so none is
/// asked until the user turns the timestamp on.
const SERVERS: &[(&str, &str)] = &[("DigiCert", "http://timestamp.digicert.com"), ("Sectigo", "http://timestamp.sectigo.com")];

/// The last choice, kept between documents.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Choice {
    pub on: bool,
    pub url: String,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { on: false, url: SERVERS.first().map(|(_, url)| (*url).to_owned()).unwrap_or_default() }
    }
}

impl Choice {
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, muted: egui::Color32) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        ui.add(widgets::checkbox(&mut self.on, tl!("Add a timestamp")));
        if !self.on {
            return;
        }
        ui.horizontal(|ui| {
            let l = ui.label(tl!("Timestamp server"));
            ui.add(widgets::line(&mut self.url).desired_width(224.0)).labelled_by(l.id);
            for (name, url) in SERVERS {
                if ui.add(widgets::radio(self.url.trim() == *url, *name)).clicked() {
                    self.url = (*url).to_owned();
                }
            }
        });
        ui.label(egui::RichText::new(tl!("Needs the internet. Only a hash of the signature is sent, not the document.")).small().color(muted));
    }
}

impl PdfCraftApp {
    /// Sign, with the timestamp when it is on. Without an answer from the server nothing is
    /// signed: a signature that lacks the timestamp asked for would pass unnoticed.
    pub(crate) fn sign_and_stamp(&self, doc: DocId, id: &DigitalId, opts: SignOptions) -> Result<Arc<Vec<u8>>, String> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.timestamp.on {
            let server = pdfcraft_nexus_token::Server::new(&self.timestamp.url)?;
            return self.session.sign_with_timestamp(doc, id, opts, &server).map_err(|e| e.to_string());
        }
        self.session.sign(doc, id, opts).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::io::{Read as _, Write as _};
    use std::path::{Path, PathBuf};

    use egui_kittest::{Harness, kittest::Queryable};
    use pdfcraft_engine::sign::{DigestAlg, Time, pkcs12, timestamp};

    use super::*;
    use crate::sign_ui::SignStep;

    fn id_file() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../sign/tests/data/ec-p256.p12")
    }

    /// The Sign as window for a digital ID in a file, its password typed, saving to `out`.
    fn window(out: &Path) -> Harness<'static, PdfCraftApp> {
        let bytes = pdfcraft_engine::Session::new().create_from_text("t", "Hợp đồng").unwrap();
        let out = out.to_string_lossy().into_owned();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 860.0)).build_eframe(move |_| {
            let mut a = PdfCraftApp::new();
            a.set_option("language", "vi").unwrap();
            a.open_bytes("hop-dong.pdf", None, bytes.to_vec()).unwrap();
            let id = pkcs12::open(&std::fs::read(id_file()).unwrap(), "test").unwrap();
            let i = a.add_digital_id(&id_file().to_string_lossy(), &id.certificate);
            a.start_signing(0, Some([60.0, 60.0, 300.0, 130.0]), None, None);
            let d = a.sign_draft.as_mut().unwrap();
            (d.step, d.selected, d.password) = (SignStep::SignAs, Some(i), "test".into());
            a.save_override = Some(out);
            a
        });
        h.run_steps(3);
        h
    }

    fn sign_with(h: &mut Harness<'static, PdfCraftApp>, url: &str) {
        h.get_by_label("Thêm dấu thời gian").click();
        h.run_steps(2);
        h.get_by_label("Cần có mạng. Chỉ gửi mã băm của chữ ký, không gửi tài liệu.");
        h.state_mut().timestamp.url = url.into();
        h.get_all_by_label("Ký").last().unwrap().click();
        h.run_steps(6);
    }

    /// A timestamp server on this computer, for one signature.
    fn server() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
            let query = loop {
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "the request ended early");
                got.extend_from_slice(&buf[..n]);
                if let Some(at) = got.windows(4).position(|w| w == b"\r\n\r\n")
                    && let Ok(q) = timestamp::parse_request(&got[at + 4..])
                {
                    break q;
                }
            };
            let id = pkcs12::open(&std::fs::read(id_file()).unwrap(), "test").unwrap();
            let time = Time { year: 2026, month: 12, day: 27, hour: 5, minute: 0, second: 0 };
            let signer = timestamp::TimestampSigner { key: &id.key, certificate: &id.certificate, chain: &id.chain, digest: DigestAlg::Sha256 };
            let issued = timestamp::TimestampIssuance { query: &query, policy: "1.2.3.4", generation_time: time, serial: 7 };
            let body = timestamp::respond(signer, issued).unwrap();
            write!(s, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len()).unwrap();
            s.write_all(&body).unwrap();
        });
        url
    }

    #[test]
    fn a_signature_gets_the_servers_timestamp_and_the_choice_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("ky.pdf");
        let mut h = window(&out);
        assert!(!h.state().timestamp.on, "nothing is sent anywhere until the user asks");
        let url = server();
        sign_with(&mut h, &url);
        assert!(h.state().sign_draft.is_none(), "{:?}", h.state().sign_draft.as_ref().unwrap().error);
        let doc = h.state().active_ids().unwrap().1;
        let app = h.state();
        assert!(app.session.get(doc).unwrap().signatures.iter().any(|s| s.signed && s.timestamp));
        let mut later = PdfCraftApp::new();
        later.restore(&app.persist());
        assert_eq!(later.timestamp, Choice { on: true, url });
    }

    #[test]
    fn without_the_server_nothing_is_signed_and_the_reason_is_in_vietnamese() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("ky.pdf");
        let mut h = window(&out);
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        sign_with(&mut h, &format!("http://{free}"));
        let said = crate::nexus_errors::say_shown(h.state().sign_draft.as_ref().unwrap().error.as_deref().unwrap());
        assert!(said.starts_with("Máy chủ dấu thời gian không trả lời"), "{said}");
        assert!(!out.exists());
    }

    /// With a timestamp authority of another make (`crates/nexus-token/tests/tsa.sh` runs one).
    #[test]
    #[ignore = "needs a timestamp server: run crates/nexus-token/tests/tsa.sh"]
    fn another_makers_server_is_understood() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = window(&dir.path().join("ky.pdf"));
        sign_with(&mut h, &std::env::var("NEXUS_TSA_URL").expect("run tsa.sh"));
        assert!(h.state().sign_draft.is_none(), "{:?}", h.state().sign_draft.as_ref().unwrap().error);
        let doc = h.state().active_ids().unwrap().1;
        let signatures = &h.state().session.get(doc).unwrap().signatures;
        let s = signatures.iter().find(|s| s.signed && s.timestamp).unwrap();
        // Its token checks out; its certificate is made up, so it isn't trusted.
        assert!(s.details.iter().any(|d| d.message.contains("not in your list of trusted certificates")), "{:?}", s.details);
        assert!(!s.details.iter().any(|d| d.message.contains("could not be verified")), "{:?}", s.details);
    }
}
