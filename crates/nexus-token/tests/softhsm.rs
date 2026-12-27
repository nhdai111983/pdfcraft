//! With a real PKCS #11 driver. `softhsm.sh` beside this file makes a software token, runs these
//! and lets OpenSSL check what was signed: `bash crates/nexus-token/tests/softhsm.sh`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

use pdfcraft_nexus_token::{list, open};
use pdfcraft_sign::{Certificate, DigestAlg};

const PIN: &str = "123456";

fn env(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} isn't set: run softhsm.sh")))
}

fn print_of(c: &Certificate) -> String {
    DigestAlg::Sha256.digest(&[&c.raw]).iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
#[ignore = "needs a PKCS #11 token: run tests/softhsm.sh"]
fn a_token_lists_signs_and_refuses() {
    let (driver, out) = (env("NEXUS_TOKEN_DRIVER"), env("NEXUS_TOKEN_OUT"));
    // Listed without a PIN; the issuer's certificate and the one not for signing are not offered.
    let found = list(&driver).unwrap();
    let mut names: Vec<_> = found.ids.iter().map(Certificate::display_name).collect();
    names.sort();
    assert_eq!(names, ["Nguyễn Văn An", "Trần Thị Bình"]);
    assert_eq!(found.unusable.iter().map(|u| u.subject.as_str()).collect::<Vec<_>>(), ["Chỉ mã hóa"]);

    let message = "Điều 1. Nội dung được ký.".as_bytes();
    std::fs::write(out.join("message"), message).unwrap();
    for c in &found.ids {
        let id = open(&driver, &print_of(c), PIN).unwrap();
        assert_eq!(id.chain.len(), 1, "the issuer goes along");
        for (alg, name) in [(DigestAlg::Sha256, "sha256"), (DigestAlg::Sha384, "sha384")] {
            let signed = id.key.sign(alg, message).unwrap();
            let who = if c.display_name().starts_with('N') { "rsa" } else { "ec" };
            std::fs::write(out.join(format!("{who}.{name}")), signed).unwrap();
        }
    }

    // A wrong PIN says so, once: the token still opens with the right one.
    let print = print_of(&found.ids[0]);
    let wrong = open(&driver, &print, "000000").unwrap().key.sign(DigestAlg::Sha256, message).unwrap_err().to_string();
    assert!(wrong.contains("PIN is wrong") && !wrong.contains("000000"), "{wrong}");
    assert!(open(&driver, &print, PIN).unwrap().key.sign(DigestAlg::Sha256, message).is_ok());
    assert!(open(&driver, &print, "").is_err());
    assert!(open(&driver, "00", PIN).is_err(), "another token's certificate");
}

#[test]
fn what_is_no_driver_is_refused() {
    let me = std::env::current_exe().unwrap();
    let text = me.with_extension("txt");
    std::fs::write(&text, "not a library").unwrap();
    for path in [text.clone(), PathBuf::from("libsofthsm2.so"), PathBuf::from("/nowhere/x.so")] {
        assert!(list(&path).is_err(), "{}", path.display());
    }
    let _ = std::fs::remove_file(text);
}
