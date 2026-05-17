//! Incremental SSE parsing from a `reqwest` byte stream.

use bytes::Bytes;
use futures::{Stream, StreamExt};

/// Concatenate all `data:` lines in one SSE event (RFC allows multiple `data:` lines).
pub fn data_payload_from_sse_event(event: &str) -> Option<String> {
    let mut parts = Vec::new();
    for line in event.lines() {
        let line = line.trim_end();
        if let Some(rest) = line.strip_prefix("data:") {
            parts.push(rest.trim_start().to_string());
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

/// Yield complete SSE event bodies (text between blank lines), from a byte stream.
pub fn events_from_byte_stream(
    byte_stream: impl Stream<Item = Result<Bytes, reqwest::Error>> + Send + 'static,
) -> impl Stream<Item = Result<String, String>> + Send {
    async_stream::stream! {
        let mut pending = String::new();
        futures::pin_mut!(byte_stream);
        while let Some(item) = byte_stream.next().await {
            let chunk = match item {
                Ok(b) => b,
                Err(e) => {
                    yield Err(e.to_string());
                    continue;
                }
            };
            pending.push_str(&String::from_utf8_lossy(&chunk));
            loop {
                let split_at = pending
                    .find("\r\n\r\n")
                    .map(|i| (i, 4))
                    .or_else(|| pending.find("\n\n").map(|i| (i, 2)));
                if let Some((i, len)) = split_at {
                    let ev = pending[..i].to_string();
                    pending.drain(..i + len);
                    yield Ok(ev);
                } else {
                    break;
                }
            }
        }
        let tail = pending.trim();
        if !tail.is_empty() {
            yield Ok(tail.to_string());
        }
    }
}
