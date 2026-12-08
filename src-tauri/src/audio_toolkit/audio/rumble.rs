use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use crate::audio_toolkit::constants::WHISPER_SAMPLE_RATE;

/// A causal, two-pole 80 Hz Butterworth high-pass filter for microphone input.
/// A fresh filter starts with each recording and keeps its state across frames.
pub(super) struct RumbleFilter {
    b0: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl RumbleFilter {
    pub(super) fn new() -> Self {
        let (sin, cos) = (TAU * 80.0 / WHISPER_SAMPLE_RATE as f32).sin_cos();
        let alpha = sin / (2.0 * FRAC_1_SQRT_2);
        let scale = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 + cos) * 0.5 * scale,
            a1: -2.0 * cos * scale,
            a2: (1.0 - alpha) * scale,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub(super) fn filter(&mut self, sample: f32) -> f32 {
        let input = self.b0 * sample;
        let output = input + self.z1;
        self.z1 = self.z2 - 2.0 * input - self.a1 * output;
        self.z2 = input - self.a2 * output;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gain(frequency: f32) -> f32 {
        let mut filter = RumbleFilter::new();
        let sample_rate = WHISPER_SAMPLE_RATE as usize;
        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        for index in 0..2 * sample_rate {
            let input = (TAU * frequency * index as f32 / sample_rate as f32).sin();
            let output = filter.filter(input);
            if index >= sample_rate {
                input_energy += input * input;
                output_energy += output * output;
            }
        }
        (output_energy / input_energy).sqrt()
    }

    #[test]
    fn attenuates_rumble_and_keeps_speech_band() {
        assert!(gain(30.0) < 0.15);
        assert!(gain(200.0) > 0.98);
    }
}
