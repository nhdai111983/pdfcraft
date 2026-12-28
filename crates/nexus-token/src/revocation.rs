//! Asking a certificate's issuer whether it has been revoked: OCSP (RFC 6960 over HTTP), else the
//! issuer's revocation list. The answer counts only when it carries the issuer's signature
//! (`pdfcraft_sign::revocation`), so plain http, the usual way, is enough.
//!
//! The addresses come from the certificate, which comes from the document, so anyone may have
//! written them: they are asked only when the user says so, only by a public name, and without
//! following redirects.

use std::net::IpAddr;

use pdfcraft_sign::revocation::{CertId, CertificateList, OcspResponse, RevocationStatus};
use pdfcraft_sign::{Certificate, DigestAlg, Time, der, x509};

use crate::timestamp::agent;

/// The largest answer taken: what the verifier reads.
const MAX_ANSWER: u64 = 2 * 1024 * 1024;
/// Addresses of each kind tried: a certificate names one or two.
const TRIES: usize = 2;
/// How far the issuer's clock may be ahead of this computer's, in seconds.
const CLOCK: i64 = 5 * 60;

/// What the issuer says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Not revoked, by this `source` ("OCSP" or "CRL").
    Good { source: &'static str },
    /// Revoked at a time.
    Revoked { at: Time, source: &'static str },
    /// Nothing that can be relied on.
    Unanswered(Unanswered),
}

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unanswered {
    /// The certificate gives no address to ask that may be asked.
    NoAddress,
    /// The issuer's certificate, needed to check the answer, is nowhere to be found.
    NoIssuer,
    /// Nobody answered, or the answer isn't the issuer's.
    NotReached,
    /// The certificate has run out: issuers may stop listing it, so "not revoked" says nothing.
    Expired,
}

/// Ask the issuer of `cert` about it, as things are at `now`. `issuer` is its certificate, when
/// the signature brought it.
pub fn ask(cert: &Certificate, issuer: Option<&Certificate>, now: Time) -> Answer {
    let agent = agent(0);
    answer(cert, issuer, now, &|url, query| if public(url) { fetch(&agent, url, query) } else { None })
}

/// The bytes at `url`: of a POST of `query`, or of a GET without one.
type Fetch<'a> = &'a dyn Fn(&str, Option<&[u8]>) -> Option<Vec<u8>>;

fn fetch(agent: &ureq::Agent, url: &str, query: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut answer = match query {
        Some(q) => agent.post(url).header("content-type", "application/ocsp-request").header("accept", "application/ocsp-response").send(q),
        None => agent.get(url).call(),
    }
    .ok()?;
    if !answer.status().is_success() {
        return None;
    }
    answer.body_mut().with_config().limit(MAX_ANSWER).read_to_vec().ok()
}

/// Whether `url` names a server on the internet: http or https to a dotted name, not an address or
/// a name of this computer or its network.
fn public(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.split(':').next().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
    let last = host.rsplit('.').next().unwrap_or_default();
    host.contains('.')
        && !url.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\')
        && !authority.contains(['@', '['])
        && host.parse::<IpAddr>().is_err()
        // "0x7f.1" and "127.1" are addresses to some resolvers: a real top-level name has a letter first.
        && last.starts_with(|c: char| c.is_ascii_alphabetic())
        && !matches!(last, "localhost" | "local" | "internal" | "lan" | "home" | "corp")
}

fn answer(cert: &Certificate, issuer: Option<&Certificate>, now: Time, fetch: Fetch<'_>) -> Answer {
    let none = |why| Answer::Unanswered(why);
    if cert.is_self_signed() || (cert.ocsp_urls.is_empty() && cert.crl_urls.is_empty()) {
        return none(Unanswered::NoAddress);
    }
    let issued = |c: &Certificate| c.subject.raw == cert.issuer.raw && c.may_issue() && cert.signed_by(&c.public_key);
    let found = issuer.filter(|c| issued(c)).cloned().or_else(|| {
        let urls = issuer_urls(&cert.raw);
        urls.iter().take(TRIES).filter_map(|u| x509::load_certificates(&fetch(u, None)?).ok()).flatten().find(|c| issued(c))
    });
    let Some(issuer) = found else { return none(Unanswered::NoIssuer) };
    let times = [now, now.add_seconds(CLOCK)];
    // The issuer's clock may be a little ahead of this one, and its answer then not valid yet.
    let judged = |check: &dyn Fn(Time) -> RevocationStatus| times.iter().map(|t| check(*t)).find(|s| *s != RevocationStatus::Unknown);
    let said = |status, source| match status {
        RevocationStatus::Revoked { at } => Some(Answer::Revoked { at, source }),
        RevocationStatus::Good if !cert.valid_at(now) => Some(none(Unanswered::Expired)),
        RevocationStatus::Good => Some(Answer::Good { source }),
        RevocationStatus::Unknown => None,
    };
    let query = ocsp_request(&CertId::build(cert, &issuer, DigestAlg::Sha1));
    let by_ocsp = cert.ocsp_urls.iter().take(TRIES).find_map(|u| {
        let response = OcspResponse::parse(&fetch(u, Some(&query))?).ok()?;
        said(judged(&|t| response.check(cert, &issuer, t))?, "OCSP")
    });
    let by_list = || {
        cert.crl_urls.iter().take(TRIES).find_map(|u| {
            let list = CertificateList::parse(&fetch(u, None)?).ok()?;
            said(judged(&|t| list.check(cert, &issuer, t))?, "CRL")
        })
    };
    by_ocsp.or_else(by_list).unwrap_or(none(Unanswered::NotReached))
}

/// An `OCSPRequest` (RFC 6960 §4.1.1) about one certificate.
fn ocsp_request(id: &CertId) -> Vec<u8> {
    let cert_id =
        der::seq(&[&id.hash_alg.algorithm(), &der::octets(&id.issuer_name_hash), &der::octets(&id.issuer_key_hash), &der::uint(&id.serial)]);
    der::seq(&[&der::seq(&[&der::seq(&[&der::seq(&[&cert_id])])])])
}

/// Where the certificate says its issuer's own certificate is (`id-ad-caIssuers`, RFC 5280
/// §4.2.2.1). Looked for by its encoding: what is found has to prove itself anyway.
fn issuer_urls(cert: &[u8]) -> Vec<String> {
    const CA_ISSUERS: [u8; 10] = [0x06, 0x08, 0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x30, 0x02];
    let mut out = Vec::new();
    for (at, _) in cert.windows(CA_ISSUERS.len()).enumerate().filter(|(_, w)| *w == CA_ISSUERS) {
        let rest = cert.get(at + CA_ISSUERS.len()..).unwrap_or_default();
        // [6] IA5String: a uniformResourceIdentifier.
        if let Ok((name, _)) = der::Tlv::parse(rest)
            && name.tag == der::tag::ctx_prim(6)
            && let Ok(url) = std::str::from_utf8(name.value)
        {
            out.push(url.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use pdfcraft_sign::DigitalId;
    use pdfcraft_sign::der::tag;
    use pdfcraft_sign::pkcs12;

    use super::*;

    const OCSP: &str = "http://ocsp.example.com";
    const LIST: &str = "http://crl.example.com/a.crl";

    fn day(month: u32, day: u32) -> Time {
        Time { year: 2026, month, day, hour: 0, minute: 0, second: 0 }
    }

    /// A digital ID that is its own issuer's key, and a certificate it issued, with addresses.
    fn authority() -> (DigitalId, Certificate) {
        let open = |name: &str| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../sign/tests/data").join(name);
            pkcs12::open(&std::fs::read(path).unwrap(), "test").unwrap()
        };
        let ca = open("ec-p256.p12");
        let mut ca_cert = ca.certificate.clone();
        ca_cert.is_ca = true;
        ca_cert.has_basic_constraints = true;
        ca_cert.key_usage = None;
        // The leaf: a certificate of the authority's own making.
        let alg = ca.key.signature_algorithm(DigestAlg::Sha256);
        let name = pdfcraft_sign::Name::build("Nguyễn Thị Ngọc Ánh", "", "", "", "VN");
        let old = open("rsa-aes.p12").certificate;
        let old = der::Tlv::parse_all(&old.raw).unwrap().children().unwrap()[0].children().unwrap();
        let spki = old.iter().rev().find(|t| t.tag == tag::SEQUENCE).unwrap().raw.to_vec();
        let validity = der::seq(&[&day(1, 1).encode(), &day(12, 31).encode()]);
        let tbs = der::seq(&[&der::explicit(0, &der::int(2)), &der::uint(&[0x80, 7]), &alg, &ca_cert.subject.raw, &validity, &name.raw, &spki]);
        let sig = ca.key.sign(DigestAlg::Sha256, &tbs).unwrap();
        let mut leaf = Certificate::parse(&der::seq(&[&tbs, &alg, &der::bit_string(&sig)])).unwrap();
        leaf.ocsp_urls = vec![OCSP.into()];
        leaf.crl_urls = vec![LIST.into()];
        (DigitalId { certificate: ca_cert, ..ca }, leaf)
    }

    fn list(ca: &DigitalId, revoked: Option<&Certificate>) -> Vec<u8> {
        let alg = ca.key.signature_algorithm(DigestAlg::Sha256);
        let entries = revoked.map(|c| der::seq(&[&der::seq(&[&der::uint(&c.serial), &day(5, 2).encode()])])).unwrap_or_default();
        let tbs = der::seq(&[&der::int(1), &alg, &ca.certificate.subject.raw, &day(6, 1).encode(), &day(6, 30).encode(), &entries]);
        let sig = ca.key.sign(DigestAlg::Sha256, &tbs).unwrap();
        der::seq(&[&tbs, &alg, &der::bit_string(&sig)])
    }

    /// The issuer's answer to a query, which has to name the certificate as the issuer knows it.
    fn respond(ca: &DigitalId, query: &[u8], status: &[u8]) -> Vec<u8> {
        let mut t = der::Tlv::parse_all(query).unwrap();
        for _ in 0..4 {
            t = t.children().unwrap()[0];
        }
        let single = der::seq(&[t.raw, status, &day(6, 1).encode(), &der::explicit(0, &day(6, 30).encode())]);
        let who = der::explicit(1, &ca.certificate.subject.raw);
        let tbs = der::seq(&[&who, &day(6, 1).encode(), &der::seq(&[&single])]);
        let alg = ca.key.signature_algorithm(DigestAlg::Sha256);
        let sig = ca.key.sign(DigestAlg::Sha256, &tbs).unwrap();
        let basic = der::seq(&[&tbs, &alg, &der::bit_string(&sig)]);
        let body = der::seq(&[&der::oid("1.3.6.1.5.5.7.48.1.1"), &der::octets(&basic)]);
        der::seq(&[&der::tlv(tag::ENUMERATED, &[0]), &der::explicit(0, &body)])
    }

    #[test]
    fn the_issuer_is_asked_by_ocsp_and_its_word_is_taken() {
        let (ca, leaf) = authority();
        let ask = |status: Vec<u8>| {
            answer(&leaf, Some(&ca.certificate), day(6, 15), &|url, query| {
                assert_eq!(url, OCSP, "the list isn't fetched once OCSP answered");
                Some(respond(&ca, query.unwrap(), &status))
            })
        };
        assert_eq!(ask(der::tlv(tag::ctx_prim(0), &[])), Answer::Good { source: "OCSP" });
        assert_eq!(ask(der::tlv(tag::ctx(1), &day(5, 2).encode())), Answer::Revoked { at: day(5, 2), source: "OCSP" });
    }

    #[test]
    fn without_ocsp_the_list_answers_and_a_strangers_list_does_not() {
        let (ca, leaf) = authority();
        let ask = |now: Time, body: Vec<u8>| answer(&leaf, Some(&ca.certificate), now, &|url, _| (url == LIST).then(|| body.clone()));
        assert_eq!(ask(day(6, 15), list(&ca, None)), Answer::Good { source: "CRL" });
        assert_eq!(ask(day(6, 15), list(&ca, Some(&leaf))), Answer::Revoked { at: day(5, 2), source: "CRL" });
        let mut forged = list(&ca, None);
        let last = forged.len() - 1;
        forged[last] ^= 1;
        for (now, body) in [(day(6, 15), forged), (day(8, 1), list(&ca, None)), (day(6, 15), b"<html>".to_vec())] {
            assert_eq!(ask(now, body), Answer::Unanswered(Unanswered::NotReached));
        }
        // This computer's clock is a minute behind the issuer's.
        assert_eq!(ask(day(6, 1).add_seconds(-60), list(&ca, None)), Answer::Good { source: "CRL" });
    }

    #[test]
    fn an_answer_that_says_nothing_is_not_taken_for_good() {
        let (ca, mut leaf) = authority();
        let good =
            |leaf: &Certificate, issuer: Option<&Certificate>| answer(leaf, issuer, day(6, 15), &|url, _| (url == LIST).then(|| list(&ca, None)));
        assert_eq!(good(&leaf, None), Answer::Unanswered(Unanswered::NoIssuer));
        assert_eq!(good(&leaf, Some(&leaf)), Answer::Unanswered(Unanswered::NoIssuer), "a certificate that didn't issue it");
        leaf.not_after = day(6, 10);
        assert_eq!(good(&leaf, Some(&ca.certificate)), Answer::Unanswered(Unanswered::Expired));
        (leaf.ocsp_urls, leaf.crl_urls) = (vec![], vec![]);
        assert_eq!(good(&leaf, Some(&ca.certificate)), Answer::Unanswered(Unanswered::NoAddress));
    }

    #[test]
    fn only_public_names_are_asked() {
        for yes in ["http://ocsp.example.com", "https://crl.example.com:8080/a.crl?x=1", "http://vnpt-ca.vn/a"] {
            assert!(public(yes), "{yes}");
        }
        for no in [
            "ldap://x.example.com",
            "file:///etc/passwd",
            "http://localhost/a",
            "http://printer/a",
            "http://127.0.0.1/a",
            "http://127.1/a",
            "http://0x7f.0x1/a",
            "http://[::1]/a",
            "http://192.168.1.1/a",
            "http://nas.local/a",
            "http://user@example.com/a",
            "http://10.0.0.1\\@example.com/",
            "http://a.example.com\r\nx: y",
        ] {
            assert!(!public(no), "{no}");
        }
    }

    /// Against OpenSSL's responder and lists (`crates/nexus-token/tests/revoked.sh` runs them).
    #[test]
    #[ignore = "needs OpenSSL's responder: run crates/nexus-token/tests/revoked.sh"]
    fn openssl_is_understood() {
        let dir = std::path::PathBuf::from(std::env::var("NEXUS_CA_DIR").expect("run revoked.sh"));
        let read = |name: &str| x509::load_certificates(&std::fs::read(dir.join(name)).unwrap()).unwrap().remove(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        let now = Time::from_unix(i64::try_from(now).unwrap());
        let agent = agent(0);
        let net = |url: &str, query: Option<&[u8]>| fetch(&agent, url, query);
        let ca = read("ca.pem");
        for source in ["OCSP", "CRL"] {
            let ask = |name: &str, issuer| {
                let mut cert = read(name);
                if source == "CRL" {
                    cert.ocsp_urls.clear();
                }
                answer(&cert, issuer, now, &net)
            };
            assert_eq!(ask("good.pem", Some(&ca)), Answer::Good { source });
            // The issuer's certificate is fetched from where the certificate says it is.
            assert_eq!(ask("good.pem", None), Answer::Good { source });
            assert!(matches!(ask("bad.pem", Some(&ca)), Answer::Revoked { source: s, .. } if s == source));
        }
    }
}
