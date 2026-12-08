//! Retry an interior timestamp gap when Parakeet skipped several seconds of speech.

use std::ops::Range;

use log::{debug, warn};
use transcribe_cpp::{RunOptions, Transcript};

use super::{TranscriptionManager, PARAKEET_V2_QUANTIZED_PREFIX};
use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;
use crate::engine_supervisor::{CancelMark, EngineError};
use crate::managers::audio::create_detector;
use crate::settings::VadBackend;

const RATE: usize = WHISPER_SAMPLE_RATE as usize;
pub(super) const MIN_CHUNK_SAMPLES: usize = 20 * RATE;
const MIN_GAP_MS: i64 = 4500;
const BOUNDARY_MARGIN_MS: i64 = 300;

impl TranscriptionManager {
    pub(super) fn run_chunk(
        &self,
        mark: CancelMark,
        pcm: Vec<f32>,
        run: &RunOptions,
        model: &str,
        backend: VadBackend,
    ) -> Result<Transcript, EngineError> {
        if pcm.len() < MIN_CHUNK_SAMPLES || !model.starts_with(PARAKEET_V2_QUANTIZED_PREFIX) {
            return self.run_batch(mark, pcm, run, model);
        }

        let mut original = self.run_batch(mark, pcm.clone(), run, model)?;
        let Some((samples, at)) = retry_span(&original, pcm.len()) else {
            return Ok(original);
        };
        let audio = &pcm[samples];
        match has_sustained_speech(audio, backend, self) {
            Ok(true) => {}
            Ok(false) => return Ok(original),
            Err(error) => {
                debug!("Could not score an untranscribed gap: {error:#}");
                return Ok(original);
            }
        }

        match self.run_batch(mark, audio.to_vec(), run, model) {
            Ok(recovered) if recovered.text.split_whitespace().count() >= 4 => {
                let (before, after) = original.text.split_at(at);
                original.text =
                    format!("{} {} {}", before.trim_end(), recovered.text.trim(), after);
                debug!("Recovered speech inside a Parakeet timestamp gap");
            }
            Ok(_) => {}
            Err(EngineError::Cancelled) => return Err(EngineError::Cancelled),
            Err(error) => warn!("Could not decode speech inside a Parakeet timestamp gap: {error}"),
        }
        Ok(original)
    }
}

/// Identify one gap and the insertion point in the original text. Skip repairs
/// when the timed words do not match the text emitted by the decoder.
fn retry_span(transcript: &Transcript, len: usize) -> Option<(Range<usize>, usize)> {
    let (index, words) = transcript
        .words
        .windows(2)
        .enumerate()
        .filter(|(_, words)| {
            words[0].t1_ms > 0 && words[1].t0_ms.saturating_sub(words[0].t1_ms) >= MIN_GAP_MS
        })
        .max_by_key(|(_, words)| words[1].t0_ms.saturating_sub(words[0].t1_ms))?;
    let to_samples = |ms: i64| usize::try_from(ms).ok()?.checked_mul(RATE / 1000);
    let start = to_samples(words[0].t1_ms.checked_add(BOUNDARY_MARGIN_MS)?)?;
    let end = to_samples(words[1].t0_ms - BOUNDARY_MARGIN_MS)?;
    if end > len {
        return None;
    }

    let mut cursor = 0;
    for word in &transcript.words[..=index + 1] {
        let text = word.text.trim();
        let remaining = &transcript.text[cursor..];
        let offset = remaining.find(text)?;
        if text.is_empty() || remaining[..offset].chars().any(char::is_alphanumeric) {
            return None;
        }
        cursor += offset + text.len();
    }
    Some((start..end, cursor - words[1].text.trim().len()))
}

fn has_sustained_speech(
    audio: &[f32],
    backend: VadBackend,
    manager: &TranscriptionManager,
) -> anyhow::Result<bool> {
    let mut vad = create_detector(backend, &manager.app_handle)?;
    let frame = vad.frame_samples();
    let scores = vad.score(&audio[..audio.len() / frame * frame])?;
    let voiced = scores.iter().filter(|&&score| score >= 0.5).count();
    Ok(voiced * frame >= 2 * RATE && voiced >= scores.len().div_ceil(3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use transcribe_cpp::Word;

    #[test]
    fn retry_spans_only_the_gap_and_inserts_before_the_next_timed_word() {
        let mut transcript = Transcript {
            text: "Café first. Later.".into(),
            words: vec![
                Word {
                    text: "Café".into(),
                    t1_ms: 600,
                    ..Default::default()
                },
                Word {
                    text: "first".into(),
                    t1_ms: 1200,
                    ..Default::default()
                },
                Word {
                    text: "Later".into(),
                    t0_ms: 7000,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let (samples, at) = retry_span(&transcript, 8 * RATE).unwrap();
        assert_eq!(samples, 24_000..107_200);
        assert_eq!(&transcript.text[at..], "Later.");
        assert!(retry_span(&transcript, 6 * RATE).is_none());
        transcript.text = "Café first. Unaligned text. Later.".into();
        assert!(retry_span(&transcript, 8 * RATE).is_none());
    }
}
