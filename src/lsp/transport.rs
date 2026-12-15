//! JSON-RPC 2.0 `Content-Length` framing over any `BufRead` / `Write` (stdin/stdout or memory).

use std::io::{BufRead, Write};
use thiserror::Error;

use crate::lsp::protocol::JsonRpcMessage;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Missing Content-Length header")]
    MissingContentLength,
    #[error("Invalid Content-Length header: {0}")]
    InvalidContentLength(String),
}

/// Reads one LSP framed JSON-RPC message. Returns `Ok(None)` on clean EOF.
pub fn read_message<R: BufRead>(reader: &mut R) -> Result<Option<JsonRpcMessage>, TransportError> {
    let mut content_length: Option<usize> = None;
    let mut header_line = String::new();

    loop {
        header_line.clear();
        let n = reader.read_line(&mut header_line)?;
        if n == 0 {
            return Ok(None);
        }
        let trimmed = header_line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some(val) = trimmed
            .strip_prefix("Content-Length:")
            .or_else(|| trimmed.strip_prefix("content-length:"))
        {
            let parsed = val
                .trim()
                .parse::<usize>()
                .map_err(|_| TransportError::InvalidContentLength(val.trim().to_string()))?;
            content_length = Some(parsed);
        }
    }

    let len = content_length.ok_or(TransportError::MissingContentLength)?;
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;
    let msg: JsonRpcMessage = serde_json::from_slice(&body)?;
    Ok(Some(msg))
}

/// Writes one LSP framed JSON-RPC message with `Content-Length` header.
pub fn write_message<W: Write>(writer: &mut W, msg: &JsonRpcMessage) -> Result<(), TransportError> {
    let body = serde_json::to_vec(msg)?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)?;
    writer.flush()?;
    Ok(())
}
