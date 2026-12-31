//! Verify both the requested extension ID and Chrome Web Store publisher.
//! Protocol and production publisher SPKI digest from Chromium's
//! components/crx_file/{crx3.proto,crx_verifier.cc}.
use aws_lc_rs::signature::{ECDSA_P256_SHA256_ASN1, RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};
use prost::Message;
use sha2::{Digest, Sha256};

const PUBLISHER: [u8; 32] = [
    0x61, 0xf7, 0xf2, 0xa6, 0xbf, 0xcf, 0x74, 0xcd, 0x0b, 0xc1, 0xfe, 0x24, 0x97, 0xcc, 0x9b, 0x04,
    0x25, 0x4c, 0x65, 0x8f, 0x79, 0xf2, 0x14, 0x53, 0x92, 0x86, 0x7e, 0xa8, 0x36, 0x63, 0x67, 0xcf,
];
const INVALID: &str = "Cannot verify the Chrome Web Store package or its extension ID.";

#[derive(Message)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ec: Vec<Proof>,
    #[prost(bytes = "vec", tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Message)]
struct Proof {
    #[prost(bytes = "vec", tag = "1")]
    key: Vec<u8>,
    #[prost(bytes = "vec", tag = "2")]
    signature: Vec<u8>,
}
#[derive(Message)]
struct SignedData {
    #[prost(bytes = "vec", tag = "1")]
    id: Vec<u8>,
}

pub(super) fn verified_zip<'a>(id: &str, bytes: &'a [u8]) -> Result<&'a [u8], &'static str> {
    let data = bytes.strip_prefix(b"Cr24\x03\0\0\0").ok_or(INVALID)?;
    let (size, data) = data.split_first_chunk::<4>().ok_or(INVALID)?;
    let size = u32::from_le_bytes(*size) as usize;
    if size > 256 * 1024 {
        return Err(INVALID);
    }
    let (header, archive) = data.split_at_checked(size).ok_or(INVALID)?;
    let header = Header::decode(header).map_err(|_| INVALID)?;
    let signed = SignedData::decode(header.signed.as_slice()).map_err(|_| INVALID)?;
    if signed.id.len() != 16
        || header.rsa.len() + header.ec.len() > 8
        || !signed
            .id
            .iter()
            .flat_map(|b| [b'a' + (b >> 4), b'a' + (b & 15)])
            .eq(id.bytes())
    {
        return Err(INVALID);
    }
    let mut message = Vec::with_capacity(20 + header.signed.len() + archive.len());
    message.extend_from_slice(b"CRX3 SignedData\0");
    message.extend_from_slice(&(header.signed.len() as u32).to_le_bytes());
    message.extend_from_slice(&header.signed);
    message.extend_from_slice(archive);
    let mut developer = false;
    let mut publisher = false;
    for (proof, algorithm) in header
        .rsa
        .iter()
        .map(|p| {
            (
                p,
                &RSA_PKCS1_2048_8192_SHA256 as &dyn aws_lc_rs::signature::VerificationAlgorithm,
            )
        })
        .chain(header.ec.iter().map(|p| (p, &ECDSA_P256_SHA256_ASN1 as _)))
    {
        UnparsedPublicKey::new(algorithm, &proof.key)
            .verify(&message, &proof.signature)
            .map_err(|_| INVALID)?;
        let hash: [u8; 32] = Sha256::digest(&proof.key).into();
        developer |= hash[..16] == signed.id;
        publisher |= hash == PUBLISHER;
    }
    if !developer || !publisher {
        return Err(INVALID);
    }
    Ok(archive)
}
