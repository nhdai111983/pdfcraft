#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
//! NexusOffice: digital IDs on a USB token or smart card, reached through the PKCS #11 driver its
//! maker installs. For tokens Windows doesn't list in its own certificate store
//! (`pdfcraft_sign::windows`), and for macOS and Linux.
//!
//! Certificates are read without the PIN. The PIN is asked for one signature at a time, tried
//! once and never again by itself: a few wrong ones lock a token for good.

#[cfg(not(target_arch = "wasm32"))]
mod drivers;
#[cfg(not(target_arch = "wasm32"))]
mod pkcs11;
#[cfg(not(target_arch = "wasm32"))]
mod revocation;
#[cfg(not(target_arch = "wasm32"))]
mod timestamp;

#[cfg(not(target_arch = "wasm32"))]
pub use drivers::{Driver, known};
#[cfg(not(target_arch = "wasm32"))]
pub use pkcs11::{Listing, Unusable, list, open};
#[cfg(not(target_arch = "wasm32"))]
pub use revocation::{Answer, Unanswered, ask};
#[cfg(not(target_arch = "wasm32"))]
pub use timestamp::Server;

/// How a token's identity is written in the list of digital IDs: `token:<fingerprint>|<driver>`.
pub const PREFIX: &str = "token:";

/// The reference to the certificate with this SHA-256 `fingerprint` behind the driver at `path`.
pub fn reference(fingerprint: &str, path: &str) -> String {
    let hex: String = fingerprint.chars().filter(char::is_ascii_hexdigit).map(|c| c.to_ascii_lowercase()).collect();
    format!("{PREFIX}{hex}|{path}")
}

/// The fingerprint and the driver of a [`reference`].
pub fn parse(reference: &str) -> Option<(&str, &str)> {
    let (fingerprint, path) = reference.strip_prefix(PREFIX)?.split_once('|')?;
    (!fingerprint.is_empty() && !path.is_empty()).then_some((fingerprint, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_reads_back_whatever_the_drivers_path() {
        let r = reference("AB 0C 1D", r"C:\Program Files\Hãng | 1\p11.dll");
        assert_eq!(parse(&r), Some(("ab0c1d", r"C:\Program Files\Hãng | 1\p11.dll")));
        for wrong in ["", "token:", "token:|x", "token:ab|", "windows:ab|x"] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
