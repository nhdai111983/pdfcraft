//! Listing and signing through a PKCS #11 driver (OASIS PKCS #11 v2.40).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use cryptoki::context::{CInitializeArgs, CInitializeFlags, Pkcs11};
use cryptoki::error::{Error, RvError};
use cryptoki::mechanism::{Mechanism, MechanismType};
use cryptoki::object::{Attribute, AttributeType, CertificateType, KeyType, ObjectClass, ObjectHandle};
use cryptoki::session::{Session, UserType};
use cryptoki::slot::Slot;
use cryptoki::types::AuthPin;
use pdfcraft_sign::keys::{DigestAlg, ExternalKey, PrivateKey, PublicKey};
use pdfcraft_sign::{Certificate, DigitalId, SignError};
use zeroize::Zeroizing;

/// More certificates than any token holds: a driver answering with more is not believed.
const MAX_CERTIFICATES: usize = 256;

/// A certificate on a token that can't sign, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unusable {
    pub subject: String,
    pub fingerprint: String,
    /// A clause that follows the name, as `pdfcraft_sign::windows::Unusable::reason`.
    pub reason: String,
}

/// What the tokens behind a driver hold.
#[derive(Default)]
pub struct Listing {
    pub ids: Vec<Certificate>,
    pub unusable: Vec<Unusable>,
}

fn fail(what: impl Into<String>) -> SignError {
    SignError::Crypto(what.into())
}

/// The driver at `path`, loaded and started once: PKCS #11 has one state for the whole program.
fn driver(path: &Path) -> Result<Pkcs11, SignError> {
    static LOADED: OnceLock<Mutex<HashMap<PathBuf, Pkcs11>>> = OnceLock::new();
    // A name without a folder would be looked for along the system's search path.
    if !path.is_absolute() || !path.is_file() {
        return Err(fail(format!("the token's driver isn't there: {}", path.display())));
    }
    let mut loaded = LOADED.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(d) = loaded.get(path) {
        return Ok(d.clone());
    }
    let d = Pkcs11::new(path).map_err(|e| match e {
        Error::LibraryLoading(_) => {
            fail("the token's driver couldn't be loaded: it isn't a PKCS #11 driver, or it is a 32-bit one (the 64-bit one is needed)")
        }
        e => fail(format!("the token's driver doesn't work: {}", describe(&e))),
    })?;
    match d.initialize(CInitializeArgs::new(CInitializeFlags::OS_LOCKING_OK)) {
        Ok(()) | Err(Error::Pkcs11(RvError::CryptokiAlreadyInitialized, _)) => {}
        Err(e) => return Err(fail(format!("the token's driver couldn't be started: {}", describe(&e)))),
    }
    loaded.insert(path.to_path_buf(), d.clone());
    Ok(d)
}

/// The user's words for a PKCS #11 error.
fn describe(e: &Error) -> String {
    match e {
        Error::Pkcs11(rv, _) => match rv {
            RvError::PinIncorrect => "the PIN is wrong. A few wrong PINs lock the token".into(),
            RvError::PinLocked => "the token is locked after too many wrong PINs; its issuer can unlock it".into(),
            RvError::PinExpired => "the PIN has expired: change it with the token's own program".into(),
            RvError::PinInvalid | RvError::PinLenRange => "the PIN has the wrong length or characters".into(),
            RvError::TokenNotPresent | RvError::DeviceRemoved | RvError::SlotIdInvalid => "the token isn't connected".into(),
            RvError::FunctionCanceled => "it was cancelled on the token".into(),
            other => format!("the token answered {other:?}"),
        },
        other => other.to_string(),
    }
}

fn der_of(session: &Session, object: ObjectHandle, what: AttributeType) -> Option<Vec<u8>> {
    session.get_attributes(object, &[what]).ok()?.into_iter().find_map(|a| match a {
        Attribute::Value(v) | Attribute::Id(v) => Some(v),
        _ => None,
    })
}

/// A certificate's bytes and its `CKA_ID`, which its private key shares.
type Held = (Vec<u8>, Vec<u8>);

/// Each X.509 certificate on the token `session` is open to.
fn certificates(session: &Session) -> Result<Vec<Held>, SignError> {
    let wanted = [Attribute::Class(ObjectClass::CERTIFICATE), Attribute::CertificateType(CertificateType::X_509)];
    let found = session.find_objects(&wanted).map_err(|e| fail(format!("the token couldn't be read: {}", describe(&e))))?;
    Ok(found
        .into_iter()
        .take(MAX_CERTIFICATES)
        .filter_map(|o| Some((der_of(session, o, AttributeType::Value)?, der_of(session, o, AttributeType::Id).unwrap_or_default())))
        .collect())
}

fn slots(d: &Pkcs11) -> Result<Vec<Slot>, SignError> {
    let slots = d.get_slots_with_token().map_err(|e| fail(format!("the token couldn't be looked for: {}", describe(&e))))?;
    if slots.is_empty() { Err(fail("no token is connected. Plug it in and try again")) } else { Ok(slots) }
}

fn fingerprint(der: &[u8]) -> String {
    DigestAlg::Sha256.digest(&[der]).iter().map(|b| format!("{b:02x}")).collect()
}

/// The certificates on the tokens behind the driver at `path`. Asks for no PIN. Those of the
/// issuers, which tokens carry along, are left out; one of a person that can't sign is listed
/// with why.
pub fn list(path: &Path) -> Result<Listing, SignError> {
    let d = driver(path)?;
    let mut out = Listing::default();
    let mut trouble = None;
    for slot in slots(&d)? {
        // One token that can't be read doesn't hide the others.
        let read = d.open_ro_session(slot).map_err(|e| fail(describe(&e))).and_then(|s| certificates(&s));
        let certs = match read {
            Ok(c) => c,
            Err(e) => {
                trouble = Some(e);
                continue;
            }
        };
        for (der, _) in certs {
            let print = fingerprint(&der);
            let seen = out.ids.iter().any(|c| c.raw == der) || out.unusable.iter().any(|u| u.fingerprint == print);
            let Ok(cert) = Certificate::parse(&der) else { continue };
            if seen || cert.is_ca {
                continue;
            }
            let reason = if cert.public_key.store_signing_key().is_none() {
                Some(format!("its {} key can't sign through Nexus PDF yet (RSA, P-256 and P-384 only)", cert.public_key.describe()))
            } else {
                cert.signing_problem_clause()
            };
            match reason {
                Some(reason) => out.unusable.push(Unusable { subject: cert.display_name(), fingerprint: print, reason }),
                None => out.ids.push(cert),
            }
        }
    }
    match trouble {
        Some(e) if out.ids.is_empty() && out.unusable.is_empty() => Err(e),
        _ => Ok(out),
    }
}

/// The identity whose certificate has this SHA-256 `fingerprint` (hex), behind the driver at
/// `path`. The PIN is not tried here but at the signature.
pub fn open(path: &Path, fingerprint_hex: &str, pin: &str) -> Result<DigitalId, SignError> {
    let d = driver(path)?;
    let mut found = None;
    let mut issuers = Vec::new();
    for slot in slots(&d)? {
        let Ok(session) = d.open_ro_session(slot) else { continue };
        for (der, id) in certificates(&session)? {
            let Ok(cert) = Certificate::parse(&der) else { continue };
            if found.is_none() && fingerprint(&der).eq_ignore_ascii_case(fingerprint_hex) {
                found = Some((slot, id, cert));
            } else if cert.is_ca {
                issuers.push(cert);
            }
        }
    }
    let Some((slot, id, certificate)) = found else {
        return Err(fail("the token with this digital ID isn't connected"));
    };
    if pin.is_empty() {
        return Err(fail("type the token's PIN"));
    }
    let public = certificate.public_key.clone();
    let key = TokenKey { driver: d, slot, id, public: public.clone(), pin: Zeroizing::new(pin.to_string()) };
    let friendly_name = Some(certificate.display_name());
    Ok(DigitalId { key: PrivateKey::external(public, Arc::new(key)), certificate, chain: issuers, friendly_name })
}

struct TokenKey {
    driver: Pkcs11,
    slot: Slot,
    id: Vec<u8>,
    public: PublicKey,
    pin: Zeroizing<String>,
}

/// Logs out when it goes, so a signature leaves no open door for other programs on the token.
struct LoggedIn<'a>(&'a Session);

impl Drop for LoggedIn<'_> {
    fn drop(&mut self) {
        let _ = self.0.logout();
    }
}

impl TokenKey {
    fn private_key(&self, session: &Session, rsa: bool) -> Result<ObjectHandle, SignError> {
        let kind = Attribute::KeyType(if rsa { KeyType::RSA } else { KeyType::EC });
        let mut wanted = vec![Attribute::Class(ObjectClass::PRIVATE_KEY), kind];
        if !self.id.is_empty() {
            wanted.push(Attribute::Id(self.id.clone()));
        }
        let keys = session.find_objects(&wanted).map_err(|e| fail(format!("the token's key couldn't be found: {}", describe(&e))))?;
        match keys.as_slice() {
            [key] => Ok(*key),
            [] => Err(fail("the token doesn't hold the private key of this certificate")),
            _ => Err(fail("the token doesn't say which of its keys belongs to this certificate")),
        }
    }

    /// Whether the token hashes itself with `m` for RSA.
    fn hashes(&self, m: MechanismType) -> bool {
        self.driver.get_mechanism_list(self.slot).is_ok_and(|l| l.contains(&m))
    }
}

impl ExternalKey for TokenKey {
    fn sign(&self, alg: DigestAlg, msg: &[u8]) -> Result<Vec<u8>, SignError> {
        let session = self.driver.open_ro_session(self.slot).map_err(|e| fail(format!("the token couldn't be opened: {}", describe(&e))))?;
        let pin = AuthPin::new(self.pin.as_str().to_string().into());
        match session.login(UserType::User, Some(&pin)) {
            Ok(()) | Err(Error::Pkcs11(RvError::UserAlreadyLoggedIn, _)) => {}
            Err(e) => return Err(fail(format!("the token didn't open: {}", describe(&e)))),
        }
        let _out = LoggedIn(&session);
        let rsa = matches!(self.public, PublicKey::Rsa { .. });
        let key = self.private_key(&session, rsa)?;
        let digest = alg.digest(&[msg]);
        let whole = match alg {
            DigestAlg::Sha256 => Some((Mechanism::Sha256RsaPkcs, MechanismType::SHA256_RSA_PKCS)),
            DigestAlg::Sha384 => Some((Mechanism::Sha384RsaPkcs, MechanismType::SHA384_RSA_PKCS)),
            DigestAlg::Sha512 => Some((Mechanism::Sha512RsaPkcs, MechanismType::SHA512_RSA_PKCS)),
            _ => None,
        };
        let signed = match whole.filter(|(_, m)| rsa && self.hashes(*m)) {
            Some((m, _)) => session.sign(&m, key, msg),
            None if rsa => {
                let info = digest_info(alg, &digest).ok_or_else(|| fail("the token can't sign with this hash"))?;
                session.sign(&Mechanism::RsaPkcs, key, &info)
            }
            None => session.sign(&Mechanism::Ecdsa, key, &digest),
        };
        let raw = signed.map_err(|e| fail(format!("the token didn't sign: {}", describe(&e))))?;
        let der = self.public.store_signature_der(&raw)?;
        Ok(der)
    }
}

/// The DER `DigestInfo` PKCS #1 v1.5 signs (RFC 8017 §9.2, note 1).
fn digest_info(alg: DigestAlg, digest: &[u8]) -> Option<Vec<u8>> {
    let last = match alg {
        DigestAlg::Sha256 => 1,
        DigestAlg::Sha384 => 2,
        DigestAlg::Sha512 => 3,
        _ => return None,
    };
    let n = u8::try_from(digest.len()).ok()?;
    let mut out =
        vec![0x30, 0x11u8.checked_add(n)?, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, last, 0x05, 0x00, 0x04, n];
    out.extend_from_slice(digest);
    Some(out)
}
