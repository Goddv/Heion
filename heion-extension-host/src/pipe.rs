//! Bounded transport shared by the browser supervisor and the isolated worker.
use super::{Engine, MAX_INPUT, MAX_RESPONSE};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{BufRead, Read, Write};

pub fn encode(value: &impl Serialize, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > limit {
        return Err("Extension payload too large".into());
    }
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn send(out: &mut impl Write, bytes: &[u8]) -> Result<(), String> {
    out.write_all(bytes)
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

pub fn read<T: DeserializeOwned>(input: &mut impl BufRead, limit: usize) -> Result<T, String> {
    let mut bytes = Vec::new();
    input
        .take(limit as u64 + 1)
        .read_until(b'\n', &mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.last() != Some(&b'\n') {
        return Err("Extension process closed or exceeded quota".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}

/// Call only after the platform launcher has verified process containment.
pub fn serve() -> Result<(), String> {
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    // A cold OS launch can take longer than a script event. No extension
    // bytes reach the process until the supervisor receives this handshake.
    send(&mut output, b"true\n")?;
    let (bundle, state) = read(&mut input, MAX_INPUT)?;
    let mut engine = Engine::new(bundle, state)?;
    while let Ok(event) = read(&mut input, MAX_INPUT) {
        let reply = engine.step(event)?;
        send(&mut output, &encode(&reply, MAX_RESPONSE)?)?;
    }
    Ok(())
}
