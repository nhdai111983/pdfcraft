//! NexusOffice: Signatures panel ▸ Check revocation: asks the authority that issued the
//! signer's certificate whether it has been revoked. Only when the user clicks: the address comes
//! from the document, and asking tells its owner that the signature is being looked at. Not on the
//! web, where a page may not ask other servers.

use std::cell::RefCell;

use pdfcraft_engine::IssuerWord;
use pdfcraft_engine::sign::{Certificate, SignatureInfo, Time};

use crate::PdfCraftApp;

type Said = pdfcraft_nexus_token::Answer;

#[derive(Default)]
struct State {
    /// The certificate being asked about, and where its answer arrives.
    asking: Option<(Vec<u8>, std::sync::mpsc::Receiver<Said>)>,
    /// What issuers said since the app started.
    words: Vec<IssuerWord>,
    /// Certificates that got no answer, and why.
    silent: Vec<(Vec<u8>, &'static str)>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn now() -> Time {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    Time::from_unix(i64::try_from(secs).unwrap_or(i64::MAX))
}

/// The button under a signature, and what came of it when the issuer gave no answer. An answer
/// is said among the signature's details.
pub(crate) fn row(ui: &mut egui::Ui, sig: &SignatureInfo) {
    let Some(cert) = sig.certificate.as_ref().filter(|c| !c.is_self_signed()) else { return };
    STATE.with_borrow_mut(|s| {
        ui.horizontal_wrapped(|ui| {
            let busy = s.asking.is_some();
            let hint = tl!("Asks the certificate's issuer over the internet. Only the certificate's number is sent, not the document.");
            if ui.add_enabled(!busy, egui::Button::new(tl!("Check revocation"))).on_hover_text(hint).clicked() {
                start(s, ui.ctx(), cert, sig.chain.get(1));
            }
            if s.asking.as_ref().is_some_and(|(c, _)| *c == cert.raw) {
                ui.spinner();
                ui.label(tl!("Asking the issuer…"));
            } else if let Some((_, why)) = s.silent.iter().find(|(c, _)| *c == cert.raw) {
                ui.label(egui::RichText::new(tl!(*why)).color(crate::theme::WARNING));
            }
        });
    });
}

fn start(s: &mut State, ctx: &egui::Context, cert: &Certificate, issuer: Option<&Certificate>) {
    let (send, receive) = std::sync::mpsc::channel();
    s.silent.retain(|(c, _)| *c != cert.raw);
    s.asking = Some((cert.raw.clone(), receive));
    let (cert, issuer, ctx) = (cert.clone(), issuer.cloned(), ctx.clone());
    // A thread that can't start drops `send`, which reads as no answer.
    let _ = std::thread::Builder::new().name("revocation".into()).spawn(move || {
        let _ = send.send(pdfcraft_nexus_token::ask(&cert, issuer.as_ref(), now()));
        ctx.request_repaint();
    });
}

/// Take an answer that has arrived.
fn receive(s: &mut State) {
    use pdfcraft_nexus_token::{Answer, Unanswered};
    use std::sync::mpsc::TryRecvError;
    let Some((certificate, answers)) = &s.asking else { return };
    let certificate = certificate.clone();
    let answer = match answers.try_recv() {
        Ok(a) => a,
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Answer::Unanswered(Unanswered::NotReached),
    };
    s.asking = None;
    let (revoked, source) = match answer {
        Answer::Good { source } => (None, source),
        Answer::Revoked { at, source } => (Some(at), source),
        Answer::Unanswered(why) => {
            let why = match why {
                Unanswered::NoAddress => "The certificate doesn't say where to ask.",
                Unanswered::NoIssuer => "The issuer's certificate wasn't found, so its answer can't be checked.",
                Unanswered::NotReached => "The issuer gave no usable answer. Check the internet connection and try again.",
                Unanswered::Expired => "The certificate has expired; its issuer may no longer keep track of it.",
            };
            s.silent.push((certificate, why));
            return;
        }
    };
    s.words.retain(|w| w.certificate != certificate);
    s.words.push(IssuerWord { certificate, revoked, source, asked: now() });
}

impl PdfCraftApp {
    /// Every frame: put the issuers' answers into the verdicts, new ones and those an edit or a
    /// newly opened document has validated without them.
    pub(crate) fn apply_issuer_words(&mut self) {
        let changed = STATE.with_borrow_mut(|s| {
            receive(s);
            if s.words.is_empty() { Vec::new() } else { self.session.nexus_apply_issuer_words(&s.words) }
        });
        for view in self.views.iter_mut().filter(|v| changed.contains(&v.id)) {
            view.invalidate_content();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::path::Path;

    use egui_kittest::{Harness, kittest::Queryable};
    use pdfcraft_engine::sign::pkcs12;
    use pdfcraft_engine::{SignOptions, SignatureStatus};

    use super::*;
    use crate::RightPanel;

    /// A document signed by an identity with an issuer, which is trusted, its entry open.
    fn signed() -> Harness<'static, PdfCraftApp> {
        STATE.set(State::default());
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sign/tests/data/chain.p12");
        let id = pkcs12::open(&std::fs::read(path).unwrap(), "test").unwrap();
        let mut s = pdfcraft_engine::Session::new();
        let text = s.create_from_text("t", "Hợp đồng").unwrap();
        let doc = s.open_new("a.pdf", text).unwrap();
        let bytes = s.sign(doc, &id, SignOptions::default()).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1300.0, 860.0)).build_eframe(move |_| {
            let mut a = PdfCraftApp::new();
            a.set_option("language", "vi").unwrap();
            a.open_bytes("hop-dong.pdf", None, bytes.to_vec()).unwrap();
            a.trust_certificate(id.certificate.clone());
            a.right = Some(RightPanel::Signatures);
            let field = a.session.get(a.active_ids().unwrap().1).unwrap().signatures[0].field.clone();
            a.sig_expanded.push(field);
            a
        });
        h.run_steps(4);
        h
    }

    fn status(h: &Harness<'_, PdfCraftApp>) -> SignatureStatus {
        h.state().session.get(h.state().active_ids().unwrap().1).unwrap().signatures[0].status
    }

    #[test]
    fn a_revoked_certificate_makes_the_signature_invalid_and_stays_so() {
        let mut h = signed();
        assert_eq!(status(&h), SignatureStatus::Valid);
        let cert = h.state().session.get(h.state().active_ids().unwrap().1).unwrap().signatures[0].certificate.clone().unwrap();
        let word = |revoked| IssuerWord { certificate: cert.raw.clone(), revoked, source: "OCSP", asked: now() };
        STATE.with_borrow_mut(|s| s.words = vec![word(None)]);
        h.run_steps(3);
        assert_eq!(status(&h), SignatureStatus::Valid);
        h.get_by_label_contains("cho biết chứng thư chưa bị thu hồi");
        STATE.with_borrow_mut(|s| s.words = vec![word(Some(Time::from_unix(1_790_000_000)))]);
        h.run_steps(3);
        assert_eq!(status(&h), SignatureStatus::Invalid);
        h.get_by_label_contains("cho biết chứng thư đã bị thu hồi");
        // Validating again doesn't forget it.
        h.state_mut().run_command("sign.validate");
        h.run_steps(3);
        assert_eq!(status(&h), SignatureStatus::Invalid);
    }

    #[test]
    fn a_certificate_without_an_address_says_so_in_vietnamese() {
        let mut h = signed();
        h.get_by_label("Kiểm tra thu hồi").click();
        for _ in 0..100 {
            h.run_steps(1);
            if STATE.with_borrow(|s| !s.silent.is_empty()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        h.run_steps(2);
        h.get_by_label("Chứng thư không ghi địa chỉ để hỏi.");
        assert_eq!(status(&h), SignatureStatus::Valid, "no answer changes nothing");
    }
}
