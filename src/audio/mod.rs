// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

pub(crate) mod buffer;
pub(crate) mod capture;
pub(crate) mod chunking;
pub(crate) mod file_decoder;

pub(crate) use capture::AudioCapture;

/// The rate every transcription engine works at (Whisper, Parakeet and
/// Qwen3-ASR all take 16 kHz mono f32). Captured and decoded audio is
/// resampled to it.
pub(crate) const SAMPLE_RATE: u32 = 16_000;

/// Root mean square of `samples`; 0.0 for an empty slice.
pub(crate) fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mean_square =
        samples.iter().map(|sample| sample * sample).sum::<f32>() / samples.len() as f32;
    mean_square.sqrt()
}
