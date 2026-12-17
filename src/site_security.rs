//! What the connection to a site is: the TLS version and cipher it agreed,
//! and who its certificate names and who vouches for it.
//!
//! The engine reports a certificate only when it fails, so Heion asks the
//! site itself on a thread of its own: a TLS handshake and nothing more,
//! never a request, and only to an address on the public internet. The
//! answer is kept for a while, for a bounded number of sites, and shown when
//! the lock in the address pill is clicked. Clearing browsing data forgets
//! every answer.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How many sites' answers are kept. The oldest goes first.
const KEPT: usize = 64;

/// How long an answer stands. Certificates are renewed, and a site can move
/// to another server, so an answer from an hour ago is not worth showing.
const FRESH: Duration = Duration::from_secs(30 * 60);

/// What is known about a site's connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup {
    /// The handshake is still under way.
    Pending,
    Ready(Details),
    /// The handshake did not complete, and why.
    Failed(String),
    /// The site's name leads only to this computer or a private network.
    /// Heion does not knock on those on its own: a public name can be made
    /// to point anywhere, and the handshake would report what answered.
    NotPublic,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    /// "TLS 1.3", "TLS 1.2".
    pub protocol: String,
    pub cipher: String,
    /// Who the certificate was issued to.
    pub subject: String,
    /// Who issued it.
    pub issuer: String,
    /// "2026-03-01".
    pub valid_from: String,
    pub valid_until: String,
    /// How many certificates the site sent, its own included.
    pub chain: usize,
}

type Key = (String, u16);

/// Answers by site, each with when it was asked.
#[derive(Default)]
struct Cache {
    answers: HashMap<Key, (Lookup, Instant)>,
}

impl Cache {
    fn get(&mut self, key: &Key, now: Instant) -> Option<Lookup> {
        let (lookup, asked) = self.answers.get(key)?;
        // A handshake still under way is never stale: its thread will answer.
        if *lookup != Lookup::Pending && now.duration_since(*asked) > FRESH {
            self.answers.remove(key);
            return None;
        }
        Some(lookup.clone())
    }

    fn insert(&mut self, key: Key, lookup: Lookup, now: Instant) {
        self.answers.insert(key, (lookup, now));
        while self.answers.len() > KEPT {
            let Some(oldest) = self
                .answers
                .iter()
                .min_by_key(|(_, (_, asked))| *asked)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.answers.remove(&oldest);
        }
    }

    /// Store a handshake's result, unless the question was forgotten while
    /// it ran: browsing data cleared mid-handshake stays cleared.
    fn answer(&mut self, key: Key, lookup: Lookup, now: Instant) {
        if self
            .answers
            .get(&key)
            .is_some_and(|(found, _)| *found == Lookup::Pending)
        {
            self.insert(key, lookup, now);
        }
    }
}

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Forget every answer, as part of clearing browsing data.
pub fn forget_all() {
    cache().answers.clear();
}

/// The site a page's certificate is asked of: its host and port, for an
/// `https` page only.
pub fn site(url: &str) -> Option<(String, u16)> {
    let url = url::Url::parse(url).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    Some((url.host_str()?.to_owned(), url.port_or_known_default()?))
}

/// What is already known about a site, without asking it anything.
pub fn known(host: &str, port: u16) -> Option<Lookup> {
    cache().get(&(host.to_owned(), port), Instant::now())
}

/// Start a handshake with a site, unless an answer is known or one is
/// already under way. `wake` runs once the answer is in.
pub fn look_up(host: String, port: u16, wake: impl FnOnce() + Send + 'static) {
    let key = (host, port);
    let now = Instant::now();
    let mut known = cache();
    if known.get(&key, now).is_some() {
        return;
    }
    known.insert(key.clone(), Lookup::Pending, now);
    drop(known);
    let failed = key.clone();
    let spawned = std::thread::Builder::new()
        .name("heion-site-security".into())
        .spawn(move || {
            let result = match public_address(&key.0, key.1) {
                Ok(Some(address)) => match handshake(&key.0, address) {
                    Ok(details) => Lookup::Ready(details),
                    Err(why) => Lookup::Failed(why),
                },
                Ok(None) => Lookup::NotPublic,
                Err(why) => Lookup::Failed(why),
            };
            cache().answer(key, result, Instant::now());
            wake();
        });
    if spawned.is_err() {
        cache().answer(failed, Lookup::Failed("could not start".into()), now);
    }
}

/// The first address `host` resolves to on the public internet, or `None`
/// when every one is loopback, private, or otherwise not for the world.
fn public_address(host: &str, port: u16) -> Result<Option<SocketAddr>, String> {
    let addresses: Vec<SocketAddr> = (host, port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .collect();
    if addresses.is_empty() {
        return Err("no address".into());
    }
    Ok(addresses
        .into_iter()
        .find(|address| heion_core::net::is_public(address.ip())))
}

fn handshake(host: &str, address: SocketAddr) -> Result<Details, String> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = heion_core::net::client_config_builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_owned())
        .map_err(|error| error.to_string())?;
    let mut connection =
        rustls::ClientConnection::new(Arc::new(config), name).map_err(|error| error.to_string())?;
    let mut socket = TcpStream::connect_timeout(&address, Duration::from_secs(6))
        .map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| error.to_string())?;
    socket
        .set_write_timeout(Some(Duration::from_secs(6)))
        .map_err(|error| error.to_string())?;
    while connection.is_handshaking() {
        connection
            .complete_io(&mut socket)
            .map_err(|error| error.to_string())?;
    }
    // Say goodbye properly rather than leave the server waiting on a
    // request that is never coming.
    connection.send_close_notify();
    let _ = connection.complete_io(&mut socket);
    let _ = socket.flush();
    let _ = socket.read(&mut [0; 1]);

    let protocol = match connection.protocol_version() {
        Some(rustls::ProtocolVersion::TLSv1_3) => "TLS 1.3".to_owned(),
        Some(rustls::ProtocolVersion::TLSv1_2) => "TLS 1.2".to_owned(),
        Some(other) => format!("{other:?}"),
        None => String::new(),
    };
    let cipher = connection
        .negotiated_cipher_suite()
        .map(|suite| format!("{:?}", suite.suite()))
        .unwrap_or_default();
    let chain = connection.peer_certificates().unwrap_or_default();
    let leaf = chain.first().ok_or("no certificate")?;
    let parsed = parse_certificate(leaf.as_ref()).ok_or("unreadable certificate")?;
    Ok(Details {
        protocol,
        cipher: cipher.replace('_', " "),
        subject: parsed.subject,
        issuer: parsed.issuer,
        valid_from: parsed.valid_from,
        valid_until: parsed.valid_until,
        chain: chain.len(),
    })
}

struct Parsed {
    subject: String,
    issuer: String,
    valid_from: String,
    valid_until: String,
}

/// One DER element: its tag, its contents, and what follows it.
fn element(der: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (&tag, rest) = der.split_first()?;
    let (&first, rest) = rest.split_first()?;
    let (length, rest) = if first < 0x80 {
        (usize::from(first), rest)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || rest.len() < count {
            return None;
        }
        let length = rest[..count]
            .iter()
            .fold(0_usize, |length, &byte| (length << 8) | usize::from(byte));
        (length, &rest[count..])
    };
    (rest.len() >= length).then(|| (tag, &rest[..length], &rest[length..]))
}

/// The fields of an X.509 certificate shown to people, read from its DER.
fn parse_certificate(der: &[u8]) -> Option<Parsed> {
    const SEQUENCE: u8 = 0x30;
    let (tag, certificate, _) = element(der)?;
    (tag == SEQUENCE).then_some(())?;
    let (tag, tbs, _) = element(certificate)?;
    (tag == SEQUENCE).then_some(())?;
    let mut rest = tbs;
    // An explicit version comes first in every certificate since v3.
    let (tag, _, after) = element(rest)?;
    if tag == 0xa0 {
        rest = after;
    }
    let (_, _, rest) = element(rest)?; // serial number
    let (_, _, rest) = element(rest)?; // signature algorithm
    let (_, issuer, rest) = element(rest)?;
    let (_, validity, rest) = element(rest)?;
    let (_, subject, _) = element(rest)?;
    let (from_tag, from, rest) = element(validity)?;
    let (until_tag, until, _) = element(rest)?;
    Some(Parsed {
        subject: name(subject),
        issuer: name(issuer),
        valid_from: date(from_tag, from)?,
        valid_until: date(until_tag, until)?,
    })
}

/// A distinguished name as people read it: its common name, and the
/// organisation behind it where it names one.
///
/// Each relative name is a SET that may hold several attributes, and every
/// one of them is read, not only the first.
fn name(mut der: &[u8]) -> String {
    const COMMON_NAME: [u8; 3] = [0x55, 0x04, 0x03];
    const ORGANISATION: [u8; 3] = [0x55, 0x04, 0x0a];
    let (mut common, mut organisation) = (None, None);
    while let Some((_, mut set, rest)) = element(der) {
        der = rest;
        while let Some((_, pair, after)) = element(set) {
            set = after;
            let Some((_, oid, value)) = element(pair) else {
                continue;
            };
            let Some((tag, text, _)) = element(value) else {
                continue;
            };
            let Some(text) = directory_string(tag, text) else {
                continue;
            };
            if oid == COMMON_NAME {
                common.get_or_insert(text);
            } else if oid == ORGANISATION {
                organisation.get_or_insert(text);
            }
        }
    }
    match (common, organisation) {
        (Some(common), Some(organisation)) if common != organisation => {
            format!("{common} ({organisation})")
        },
        (Some(name), _) | (None, Some(name)) => name,
        (None, None) => String::new(),
    }
}

/// The text of an ASN.1 string, by the kind of string its tag says it is.
fn directory_string(tag: u8, bytes: &[u8]) -> Option<String> {
    match tag {
        // UTF8String, PrintableString, IA5String.
        0x0c | 0x13 | 0x16 => Some(String::from_utf8_lossy(bytes).into_owned()),
        // TeletexString: in practice Latin-1.
        0x14 => Some(bytes.iter().map(|&byte| char::from(byte)).collect()),
        // BMPString: UTF-16, big-endian.
        0x1e => {
            let units: Vec<u16> = bytes
                .chunks(2)
                .map(|pair| match pair {
                    [high, low] => u16::from_be_bytes([*high, *low]),
                    _ => 0xfffd,
                })
                .collect();
            Some(String::from_utf16_lossy(&units))
        },
        // UniversalString: UTF-32, big-endian.
        0x1c => Some(
            bytes
                .chunks(4)
                .map(|quad| {
                    <[u8; 4]>::try_from(quad)
                        .ok()
                        .and_then(|quad| char::from_u32(u32::from_be_bytes(quad)))
                        .unwrap_or(char::REPLACEMENT_CHARACTER)
                })
                .collect(),
        ),
        _ => None,
    }
}

/// A UTCTime or GeneralizedTime as a calendar date.
fn date(tag: u8, der: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(der).ok()?;
    let (year, rest) = match tag {
        // UTCTime: two-digit years, 1950 to 2049.
        0x17 => {
            let short: u32 = text.get(0..2)?.parse().ok()?;
            (
                if short < 50 {
                    2000 + short
                } else {
                    1900 + short
                },
                &text[2..],
            )
        },
        0x18 => (text.get(0..4)?.parse().ok()?, &text[4..]),
        _ => return None,
    };
    Some(format!("{year}-{}-{}", rest.get(0..2)?, rest.get(2..4)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_only_https_pages_for_a_certificate() {
        assert_eq!(
            site("https://example.com/a?b"),
            Some(("example.com".into(), 443))
        );
        assert_eq!(
            site("https://example.com:8443/"),
            Some(("example.com".into(), 8443))
        );
        assert_eq!(site("http://example.com/"), None);
        assert_eq!(site("heion://settings"), None);
        assert_eq!(site("not a url"), None);
    }

    #[test]
    fn reads_both_kinds_of_certificate_time() {
        assert_eq!(date(0x17, b"260301120000Z").as_deref(), Some("2026-03-01"));
        assert_eq!(date(0x17, b"991231235959Z").as_deref(), Some("1999-12-31"));
        assert_eq!(
            date(0x18, b"20510101000000Z").as_deref(),
            Some("2051-01-01")
        );
        assert_eq!(date(0x02, b"20510101"), None);
    }

    #[test]
    fn reads_a_name_with_its_organisation() {
        // SET { SEQ { OID 2.5.4.10, "Acme" } }, SET { SEQ { OID 2.5.4.3, "acme.test" } }
        let der = [
            0x31, 0x0d, 0x30, 0x0b, 0x06, 0x03, 0x55, 0x04, 0x0a, 0x0c, 0x04, b'A', b'c', b'm',
            b'e', 0x31, 0x12, 0x30, 0x10, 0x06, 0x03, 0x55, 0x04, 0x03, 0x0c, 0x09, b'a', b'c',
            b'm', b'e', b'.', b't', b'e', b's', b't',
        ];
        assert_eq!(name(&der), "acme.test (Acme)");
    }

    #[test]
    fn reads_every_attribute_of_a_multi_valued_name() {
        // SET { SEQ { OID 2.5.4.11, "Unit" }, SEQ { OID 2.5.4.3, "multi.test" } }
        let der = [
            0x31, 0x1e, 0x30, 0x0b, 0x06, 0x03, 0x55, 0x04, 0x0b, 0x0c, 0x04, b'U', b'n', b'i',
            b't', 0x30, 0x0f, 0x06, 0x03, 0x55, 0x04, 0x03, 0x0c, 0x08, b'm', b'u', b'l', b't',
            b'i', b'.', b't', b'e',
        ];
        assert_eq!(name(&der), "multi.te");
    }

    #[test]
    fn decodes_wide_directory_strings() {
        // "Ünï" as a BMPString and as a UniversalString.
        assert_eq!(
            directory_string(0x1e, &[0x00, 0xdc, 0x00, b'n', 0x00, 0xef]).as_deref(),
            Some("Ünï")
        );
        assert_eq!(
            directory_string(0x1c, &[0, 0, 0x00, 0xdc, 0, 0, 0, b'n']).as_deref(),
            Some("Ün")
        );
        assert_eq!(directory_string(0x14, &[b'G', 0xe9]).as_deref(), Some("Gé"));
        assert_eq!(directory_string(0x02, b"12"), None);
    }

    #[test]
    fn keeps_a_bounded_number_of_fresh_answers() {
        let start = Instant::now();
        let mut cache = Cache::default();
        let key = |n: usize| (format!("site{n}.test"), 443);
        for n in 0..KEPT + 5 {
            cache.insert(
                key(n),
                Lookup::Failed(String::new()),
                start + Duration::from_secs(n as u64),
            );
        }
        assert_eq!(cache.answers.len(), KEPT);
        assert!(cache.get(&key(0), start).is_none(), "oldest went first");
        let later = start + FRESH + Duration::from_secs(KEPT as u64 + 10);
        assert!(
            cache.get(&key(KEPT + 4), later).is_none(),
            "stale answers go"
        );
    }

    #[test]
    fn a_pending_handshake_is_not_stale_and_a_forgotten_one_stays_forgotten() {
        let start = Instant::now();
        let mut cache = Cache::default();
        let key = ("pending.test".to_owned(), 443);
        cache.insert(key.clone(), Lookup::Pending, start);
        assert_eq!(cache.get(&key, start + FRESH * 2), Some(Lookup::Pending));
        cache.answers.clear();
        cache.answer(key.clone(), Lookup::NotPublic, start);
        assert!(cache.get(&key, start).is_none());
    }
}
