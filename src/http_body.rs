// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

//! Bounded reads of HTTP response bodies.
//!
//! Every response this app reads into memory (LLM replies, release metadata,
//! the update check) comes from a server it does not control. A body is
//! refused when it advertises or streams more than the caller's cap, so a
//! hostile or broken server cannot exhaust memory.

use futures::StreamExt;

pub(crate) enum CappedReadError {
    /// The body advertised or streamed more than the cap.
    TooLarge,
    Transport(reqwest::Error),
}

/// Read `resp`'s whole body, refusing more than `cap` bytes.
pub(crate) async fn read_body_capped(
    resp: reqwest::Response,
    cap: usize,
) -> Result<Vec<u8>, CappedReadError> {
    if resp.content_length().is_some_and(|len| len > cap as u64) {
        return Err(CappedReadError::TooLarge);
    }
    let mut body = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(CappedReadError::Transport)?;
        if !append_capped(&mut body, &chunk, cap) {
            return Err(CappedReadError::TooLarge);
        }
    }
    Ok(body)
}

/// Append `chunk` unless `body` would then exceed `cap` bytes.
fn append_capped(body: &mut Vec<u8>, chunk: &[u8], cap: usize) -> bool {
    if chunk.len() > cap.saturating_sub(body.len()) {
        return false;
    }
    body.extend_from_slice(chunk);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_body_limit_rejects_overflow_without_appending() {
        const CAP: usize = 512 * 1024;
        let mut body = Vec::new();
        assert!(append_capped(&mut body, &vec![b' '; CAP - 1], CAP));
        assert!(append_capped(&mut body, b" ", CAP));
        assert!(!append_capped(&mut body, b"x", CAP));
        assert_eq!(body.len(), CAP);
        assert!(!append_capped(&mut Vec::new(), &vec![0; CAP + 1], CAP));
    }
}
