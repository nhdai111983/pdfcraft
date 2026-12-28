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
        // clock proves nothing.
        Some(at) if sig.timestamp_time.is_some_and(|t| t < at) => (REVOKED_LATER, at),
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
