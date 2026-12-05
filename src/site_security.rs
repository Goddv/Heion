//! What the connection to a site is: the TLS version and cipher it agreed,
//! and who its certificate names and who vouches for it.
//!
//! The engine reports a certificate only when it fails, so Heion asks the
//! site itself, once per site per run, on a thread of its own: a TLS
//! handshake and nothing more, never a request. The answer is kept for the
//! rest of the run and shown when the lock in the address pill is clicked.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// What is known about a site's connection.
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup {
    /// The handshake is still under way.
    Pending,
    Ready(Details),
    /// The handshake did not complete, and why.
    Failed(String),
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

type Cache = Mutex<HashMap<(String, u16), Lookup>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// What is known about `host`, starting a handshake the first time it is
/// asked. `ctx` is woken when the answer arrives.
pub fn lookup(host: &str, port: u16, ctx: &egui::Context) -> Lookup {
    let key = (host.to_owned(), port);
    let mut known = cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(found) = known.get(&key) {
        return found.clone();
    }
    known.insert(key.clone(), Lookup::Pending);
    drop(known);
    let ctx = ctx.clone();
    let spawned = std::thread::Builder::new()
        .name("heion-site-security".into())
        .spawn(move || {
            let result = match handshake(&key.0, key.1) {
                Ok(details) => Lookup::Ready(details),
                Err(why) => Lookup::Failed(why),
            };
            cache()
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(key, result);
            ctx.request_repaint();
        });
    if spawned.is_err() {
        return Lookup::Failed("could not start".into());
    }
    Lookup::Pending
}

fn handshake(host: &str, port: u16) -> Result<Details, String> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from(host.to_owned())
        .map_err(|error| error.to_string())?;
    let mut connection =
        rustls::ClientConnection::new(Arc::new(config), name).map_err(|error| error.to_string())?;
    let address = (host, port)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .next()
        .ok_or("no address")?;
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
fn name(mut der: &[u8]) -> String {
    const COMMON_NAME: [u8; 3] = [0x55, 0x04, 0x03];
    const ORGANISATION: [u8; 3] = [0x55, 0x04, 0x0a];
    let (mut common, mut organisation) = (None, None);
    while let Some((_, set, rest)) = element(der) {
        der = rest;
        let Some((_, pair, _)) = element(set) else {
            continue;
        };
        let Some((_, oid, value)) = element(pair) else {
            continue;
        };
        let Some((_, text, _)) = element(value) else {
            continue;
        };
        let text = String::from_utf8_lossy(text).into_owned();
        if oid == COMMON_NAME {
            common = Some(text);
        } else if oid == ORGANISATION {
            organisation = Some(text);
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
}
