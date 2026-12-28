//! NexusOffice: what a signer's certificate authority said when the user asked it
//! (`pdfcraft-ui-egui`'s `nexus_revocation`), put into the verdict of the signatures made with
//! that certificate. Like trust, it is no edit.

use pdfcraft_sign::Time;
use pdfcraft_sign::pdf::{Detail, Fill, SignatureInfo, Status as SignatureStatus};

use super::{Arc, DocId, RenderPool, Session, display_bytes, display_config, render_threads};

/// The sentences it adds to a signature's details, for the interface to translate.
const GOOD: &str = "The certificate's issuer says the certificate has not been revoked ({}).";
const REVOKED: &str = "The certificate's issuer says the certificate has been revoked ({}).";
const REVOKED_LATER: &str =
    "The certificate's issuer says the certificate has been revoked ({}), after the trusted time of signing, so the signature stands.";

/// The issuer's word on one certificate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssuerWord {
    /// The certificate, DER.
    pub certificate: Vec<u8>,
    /// When it was revoked, if it was.
    pub revoked: Option<Time>,
    /// How it was said: "OCSP" or "CRL".
    pub source: &'static str,
    /// When it was asked.
    pub asked: Time,
}

fn apply(sig: &mut SignatureInfo, word: &IssuerWord) -> bool {
    if !sig.signed || sig.certificate.as_ref().is_none_or(|c| c.raw != word.certificate) {
        return false;
    }
    let (pattern, said) = match word.revoked {
        None => (GOOD, word.asked),
        // A trusted timestamp proves the signature older than the revocation; the signer's own
        // clock proves nothing. A document timestamp's time is the revoked key's own word, so it
        // proves nothing either: a stolen key can stamp any time.
        Some(at) if !sig.doc_timestamp && sig.timestamp_time.is_some_and(|t| t < at) => (REVOKED_LATER, at),
        Some(at) => (REVOKED, at),
    };
    let said = format!("{}, {said}", word.source);
    if sig.details.iter().any(|d| d.pattern == pattern && d.fill == Fill::Value(said.clone())) {
        return false;
    }
    sig.details.retain(|d| ![GOOD, REVOKED, REVOKED_LATER].contains(&d.pattern));
    sig.details.insert(0, Detail { message: pattern.replacen("{}", &said, 1), pattern, fill: Fill::Value(said) });
    if pattern == REVOKED {
        sig.status = SignatureStatus::Invalid;
    }
    true
}

impl Session {
    /// Put `words` into the verdicts they are about, where they aren't yet: after an edit the
    /// signatures are validated anew. Returns the documents whose verdicts changed.
    pub fn nexus_apply_issuer_words(&mut self, words: &[IssuerWord]) -> Vec<DocId> {
        let mut changed = Vec::new();
        for doc in &mut self.docs {
            let mut signatures = (*doc.signatures).clone();
            let mut any = false;
            for sig in &mut signatures {
                for word in words {
                    any |= apply(sig, word);
                }
            }
            if !any {
                continue;
            }
            if doc.editor.is_some() {
                // The verdict chooses what a signature's status layers draw.
                doc.display = display_bytes(doc.editor.as_mut(), &doc.bytes, &mut signatures, &doc.captions);
                doc.renderer = RenderPool::new(doc.display.clone(), render_threads(), display_config(&doc.config));
            }
            doc.signatures = Arc::new(signatures);
            changed.push(doc.id);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;
    use crate::SignOptions;

    /// A real signature's verdict, signed after the test certificate's start date.
    fn signature() -> SignatureInfo {
        let p12 = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../sign/tests/data/ec-p256.p12")).unwrap();
        let digital_id = pdfcraft_sign::pkcs12::open(&p12, "test").unwrap();
        let mut session = Session::new().with_clock(|| 1_800_000_000);
        let blank = session.create_blank(200.0, 300.0, 1).unwrap();
        let id = session.open_new("a.pdf", blank).unwrap();
        let signed = session.sign(id, &digital_id, SignOptions::default()).unwrap();
        let reopened = session.open("signed.pdf", None, signed, None).unwrap();
        session.get(reopened).unwrap().signatures[0].clone()
    }

    #[test]
    fn a_revoked_key_cannot_vouch_for_its_own_time() {
        let mut sig = signature();
        let certificate = sig.certificate.as_ref().unwrap().raw.clone();
        let revoked = Time::from_unix(1_810_000_000);
        let word = IssuerWord { certificate, revoked: Some(revoked), source: "OCSP", asked: revoked };
        // A document timestamp whose own token, made with the revoked key, claims an earlier time.
        sig.doc_timestamp = true;
        sig.timestamp_time = Some(Time::from_unix(1_800_000_000));
        assert!(apply(&mut sig, &word));
        assert_eq!(sig.status, SignatureStatus::Invalid, "{:?}", sig.details.first());
        // A signature with a trusted authority's timestamp before the revocation still stands.
        let mut sig = signature();
        sig.timestamp_time = Some(Time::from_unix(1_800_000_000));
        let before = sig.status;
        assert!(apply(&mut sig, &word));
        assert_eq!(sig.status, before);
    }
}
