//! NexusOffice: Sign with a Digital ID ▸ Use a USB token: choosing the token's driver, listing
//! what the token holds, and opening one of its identities with the PIN.

use pdfcraft_engine::sign::{Certificate, DigitalId};
use pdfcraft_nexus_token as token;

use crate::{PdfCraftApp, widgets};

/// Whether this digital ID is on a token reached through its driver.
pub(crate) fn is_token(path: &str) -> bool {
    path.starts_with(token::PREFIX)
}

/// The driver chosen, and those found on this computer (looked for once, when first shown).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    /// A token instead of a file or a new ID.
    pub on: bool,
    pub driver: String,
    found: Option<Vec<(String, String)>>,
}

impl Draft {
    /// The fields under "Use a USB token". `true`: the user wants to look for a driver.
    pub(crate) fn ui(&mut self, ui: &mut egui::Ui, muted: egui::Color32) -> bool {
        let found = self.found.get_or_insert_with(drivers);
        if self.driver.is_empty()
            && let Some((_, path)) = found.first()
        {
            self.driver = path.clone();
        }
        let mut browse = false;
        let shown = found.iter().find(|(_, p)| *p == self.driver).map_or_else(|| self.driver.clone(), |(n, _)| n.clone());
        egui::Grid::new("id-token").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            let l = ui.label(tl!("Token driver"));
            ui.horizontal(|ui| {
                craft_ui::ComboBox::from_id_salt("token-driver")
                    .icon(crate::nexus_combo::chevron)
                    .width(280.0)
                    .truncate()
                    .selected_text(if shown.is_empty() { tl!("None found") } else { shown.as_str() })
                    .show_ui(ui, |ui| {
                        for (name, path) in found.iter() {
                            ui.selectable_value(&mut self.driver, path.clone(), name);
                        }
                    })
                    .response
                    .labelled_by(l.id);
                browse = ui.button(tl!("Browse…")).clicked();
            });
            ui.end_row();
        });
        ui.label(
            egui::RichText::new(tl!(
                "Plug the token in first. The driver comes with the token's own program; choose only a file its maker gave you, since it runs inside this app."
            ))
            .small()
            .color(muted),
        );
        browse
    }
}

fn drivers() -> Vec<(String, String)> {
    #[cfg(not(target_arch = "wasm32"))]
    return token::known().into_iter().map(|d| (d.name, d.path.to_string_lossy().into_owned())).collect();
    #[cfg(target_arch = "wasm32")]
    Vec::new()
}

/// The certificates behind `driver`, and those that can't sign with why.
#[cfg(not(target_arch = "wasm32"))]
fn list(driver: &str) -> Result<(Vec<Certificate>, Vec<token::Unusable>), String> {
    let l = token::list(std::path::Path::new(driver)).map_err(|e| e.to_string())?;
    Ok((l.ids, l.unusable))
}

/// The identity `reference` names, opened with `pin`.
pub(crate) fn open(reference: &str, pin: &str) -> Result<DigitalId, String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (fingerprint, driver) = token::parse(reference).ok_or("this digital ID can't be read")?;
        token::open(std::path::Path::new(driver), fingerprint, pin).map_err(|e| e.to_string())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (reference, pin);
        Err("A USB token can't be used in the browser.".into())
    }
}

impl PdfCraftApp {
    /// Add what the token holds to the list of digital IDs; the index of the first that signs.
    pub(crate) fn import_token_ids(&mut self) -> Result<usize, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let driver = self.sign_draft.as_ref().map(|d| d.new_id.token.driver.clone()).unwrap_or_default();
            if driver.is_empty() {
                return Err("Choose the token's driver.".into());
            }
            let (ids, unusable) = list(&driver)?;
            let mut first = None;
            for c in &ids {
                let i = self.add_digital_id(&token::reference(&c.fingerprint(), &driver), c);
                first = first.or(Some(i));
            }
            first.ok_or_else(|| match unusable.first() {
                Some(u) => format!("{}: {}", u.subject, crate::nexus_errors::say_error(&u.reason)),
                None => "There is no certificate for signing on this token.".into(),
            })
        }
        #[cfg(target_arch = "wasm32")]
        Err("A USB token can't be used in the browser.".into())
    }
}

/// The PIN field's name and what to know about it.
pub(crate) fn pin_note(ui: &mut egui::Ui, muted: egui::Color32) {
    ui.label(egui::RichText::new(tl!("A few wrong PINs lock the token. The PIN is not kept.")).small().color(muted));
}

/// The three ways to get a digital ID, as one choice.
pub(crate) fn ways(ui: &mut egui::Ui, create: &mut bool, draft: &mut Draft) {
    let mut way = if draft.on { 2 } else { u8::from(*create) };
    widgets::radio_value(ui, &mut way, 0, tl!("Use a Digital ID from a file"));
    if cfg!(not(target_arch = "wasm32")) {
        widgets::radio_value(ui, &mut way, 2, tl!("Use a Digital ID on a USB token"));
    }
    widgets::radio_value(ui, &mut way, 1, tl!("Create a new Digital ID (self-signed, saved to a password-protected file)"));
    (*create, draft.on) = (way == 1, way == 2);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use egui_kittest::{Harness, kittest::Queryable};

    use super::*;
    use crate::sign_ui::SignStep;

    fn window() -> Harness<'static, PdfCraftApp> {
        let bytes = pdfcraft_engine::Session::new().create_from_text("t", "Hợp đồng").unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 860.0)).build_eframe(move |_| {
            let mut a = PdfCraftApp::new();
            a.set_option("language", "vi").unwrap();
            a.open_bytes("hop-dong.pdf", None, bytes.to_vec()).unwrap();
            a.start_signing(0, Some([60.0, 60.0, 300.0, 130.0]), None, None);
            a
        });
        h.run_steps(3);
        h.get_by_label("Dùng chứng thư số trên USB Token").click();
        h.run_steps(2);
        h
    }

    #[test]
    fn a_driver_that_isnt_there_is_said_in_vietnamese() {
        let mut h = window();
        h.state_mut().sign_draft.as_mut().unwrap().new_id.token.driver = "/nowhere/p11.so".into();
        h.get_by_label("Tiếp tục").click();
        h.run_steps(3);
        let said = h.state().sign_draft.as_ref().unwrap().error.clone().unwrap();
        let shown = crate::nexus_errors::say_shown(&said);
        assert!(shown.starts_with("Không thấy trình điều khiển"), "{shown}");
        assert_eq!(h.state().sign_draft.as_ref().unwrap().step, SignStep::Configure);
    }

    /// The whole way with a software token (`crates/nexus-token/tests/softhsm.sh` prepares it):
    /// the signed file is left beside the token for other programs to check.
    #[test]
    #[ignore = "needs a PKCS #11 token: run crates/nexus-token/tests/softhsm.sh"]
    fn a_document_is_signed_with_a_token() {
        let driver = std::env::var("NEXUS_TOKEN_DRIVER").expect("run softhsm.sh");
        let out = std::path::PathBuf::from(std::env::var("NEXUS_TOKEN_OUT").expect("run softhsm.sh")).join("signed.pdf");
        let mut h = window();
        h.state_mut().sign_draft.as_mut().unwrap().new_id.token.driver = driver;
        h.get_by_label("Tiếp tục").click();
        h.run_steps(3);
        assert_eq!(h.state().sign_draft.as_ref().unwrap().step, SignStep::Choose);
        let an = h.state().digital_ids.iter().position(|e| e.name == "Nguyễn Văn An").unwrap();
        h.state_mut().sign_draft.as_mut().unwrap().selected = Some(an);
        h.get_by_label("Tiếp tục").click();
        h.run_steps(3);
        h.state_mut().save_override = Some(out.to_string_lossy().into_owned());

        h.state_mut().sign_draft.as_mut().unwrap().password = "000000".into();
        h.get_all_by_label("Ký").last().unwrap().click();
        h.run_steps(3);
        let said = crate::nexus_errors::say_shown(h.state().sign_draft.as_ref().unwrap().error.as_deref().unwrap());
        assert!(said.contains("sai mã PIN") && !out.exists(), "{said}");

        h.state_mut().sign_draft.as_mut().unwrap().password = "123456".into();
        h.get_all_by_label("Ký").last().unwrap().click();
        h.run_steps(6);
        assert!(h.state().sign_draft.is_none() && out.exists());
        let kept = h.state().persist();
        assert!(!kept.contains("123456"), "the PIN is not kept");
    }
}
