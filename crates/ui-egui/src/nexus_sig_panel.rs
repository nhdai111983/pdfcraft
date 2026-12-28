//! NexusOffice: the Signatures panel shows what it has to say without another click when the
//! document has one signature, the usual case: its verdict, its signer, Check revocation.
//! In the WPS layout; the classic one keeps upstream's behaviour.

use pdfcraft_engine::SignatureInfo;

/// Expand the document's only signature the first time the panel shows it. Closed by the user, it
/// stays closed.
pub(crate) fn open_only_signature(ui: &egui::Ui, sigs: &[SignatureInfo], expanded: &mut Vec<String>) {
    let mut signed = sigs.iter().filter(|s| s.signed);
    let (Some(only), None) = (signed.next(), signed.next()) else { return };
    // By its certificate too: signature fields have the same few names in every document.
    let id = egui::Id::unique("nexus-signature-shown").with((&only.field, &only.date, only.certificate.as_ref().map(|c| &c.raw)));
    if ui.data_mut(|d| d.get_temp::<()>(id).is_some()) {
        return;
    }
    ui.data_mut(|d| d.insert_temp(id, ()));
    if !expanded.contains(&only.field) {
        expanded.push(only.field.clone());
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use egui_kittest::{Harness, kittest::Queryable};

    use crate::{PdfCraftApp, RightPanel};

    #[test]
    fn the_only_signature_is_open_until_the_user_closes_it() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sign/tests/data/openssl-signed.pdf");
        let bytes = std::fs::read(path).unwrap();
        let mut h = Harness::builder().with_size(egui::vec2(1300.0, 860.0)).build_eframe(move |_| {
            let mut a = PdfCraftApp::new();
            a.set_option("language", "vi").unwrap();
            a.set_option("ui-layout", "wps").unwrap();
            a.open_bytes("a.pdf", None, bytes).unwrap();
            a.right = Some(RightPanel::Signatures);
            a
        });
        h.run_steps(4);
        h.get_by_label("Chi tiết chữ ký");
        h.state_mut().sig_expanded.clear();
        h.run_steps(4);
        assert!(h.query_by_label("Chi tiết chữ ký").is_none(), "closed stays closed");
    }
}
