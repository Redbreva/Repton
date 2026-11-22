//! Modern polyphonic warm soundscape synthesizer for Hi-Res mode.
//!
//! Translates the original BBC Micro Repton 3-channel score and sound effects into
//! a lush, stereo polyphonic analog-warm soundscape with:
//! - 28-voice polyphonic voice pool (notes overlap smoothly instead of cutting off)
//! - Role-based warm instruments (Ch 1 Lead, Ch 2 Octave Harmony Pad, Ch 3 Analog Bass)
//! - Subtle evolving harmonic ambient bed that swells gently when music is active
//! - Modernized stereo sound effects (crystal harp diamond chime, resonant stone
//!   thud/rumble, deep death impact, monster squash drop, warm sonar warning pulse)
//! - Pre-allocated stereo damped Schroeder reverb + soft analog saturation (`tanh`)
//! - Precomputed pan gains & per-sample exponential decay multipliers (zero `sqrt`/`exp`
//!   calls inside the hot 48 kHz sample loop)

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use crate::audio::SoundEvent;

const MAX_VOICES: usize = 28;

#[derive(Clone, Copy, PartialEq, Eq)]
enum VoiceKind {
    Bass,
    Harmony,
    Lead,
    DiamondChime,
    RockThud,
    DeathImpact,
    MonsterCrush,
    TimePulse,
}

#[derive(Clone, Copy)]
struct PolyVoice {
    active: bool,
    kind: VoiceKind,
    age: f32,
    total: f32,
    freq: f32,
    freq_end: f32,
    amp: f32,
    l_gain: f32,
    r_gain: f32,
    attack: f32,
    decay: f32,
    sustain: f32,
    hold: f32,
    release: f32,
    phase1: f32,
    phase2: f32,
    phase3: f32,
    // One-pole warm low-pass filter state & multiplicative decay envelope
    lp_z: f32,
    lp_cutoff_start: f32,
    lp_cutoff_end: f32,
    lp_env: f32,
    lp_mul: f32,
    // Voice-specific multiplicative decay envelopes (replace per-sample exp())
    env_a: f32,
    mul_a: f32,
    env_b: f32,
    mul_b: f32,
    // Noise PRNG state for percussive/rumble FX
    rng: u32,
}

impl Default for PolyVoice {
    fn default() -> Self {
        Self {
            active: false,
            kind: VoiceKind::Lead,
            age: 0.0,
            total: 0.76,
            freq: 220.0,
            freq_end: 220.0,
            amp: 0.0,
            l_gain: FRAC_1_SQRT_2,
            r_gain: FRAC_1_SQRT_2,
            attack: 0.01,
            decay: 0.2,
            sustain: 0.3,
            hold: 0.15,
            release: 0.4,
            phase1: 0.0,
            phase2: 0.0,
            phase3: 0.0,
            lp_z: 0.0,
            lp_cutoff_start: 2000.0,
            lp_cutoff_end: 600.0,
            lp_env: 1.0,
            lp_mul: 1.0,
            env_a: 1.0,
            mul_a: 1.0,
            env_b: 1.0,
            mul_b: 1.0,
            rng: 0x1234_5678,
        }
    }
}

impl PolyVoice {
    /// Finalise precomputed pan gains, total duration, and per-sample decay multipliers.
    fn init_rates(&mut self, pan: f32, dt: f32, rate_a: f32, rate_b: f32) {
        self.total = self.attack + self.decay + self.hold + self.release;
        self.l_gain = ((1.0 - pan) * 0.5).clamp(0.0, 1.0).sqrt();
        self.r_gain = ((1.0 + pan) * 0.5).clamp(0.0, 1.0).sqrt();
        self.lp_env = 1.0;
        self.lp_mul = (-8.0 * dt).exp();
        self.env_a = 1.0;
        self.mul_a = if rate_a > 0.0 { (-rate_a * dt).exp() } else { 1.0 };
        self.env_b = 1.0;
        self.mul_b = if rate_b > 0.0 { (-rate_b * dt).exp() } else { 1.0 };
    }

    #[inline]
    fn next_noise(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        ((x >> 8) as f32 / 8_388_608.0) - 1.0
    }

    #[inline]
    fn envelope(&self) -> f32 {
        let t = self.age;
        if t < self.attack {
            (t / self.attack.max(1e-4)).clamp(0.0, 1.0)
        } else if t < self.attack + self.decay {
            let u = (t - self.attack) / self.decay.max(1e-4);
            1.0 + (self.sustain - 1.0) * u
        } else if t < self.attack + self.decay + self.hold {
            self.sustain
        } else {
            let rt = t - (self.attack + self.decay + self.hold);
            if rt >= self.release {
                0.0
            } else {
                let u = rt / self.release.max(1e-4);
                let rem = 1.0 - u;
                self.sustain * rem * rem
            }
        }
    }

    #[inline]
    fn sample(&mut self, dt: f32, sr: f32) -> (f32, f32) {
        if self.age >= self.total {
            self.active = false;
            return (0.0, 0.0);
        }
        let env = self.envelope();
        self.age += dt;

        let raw = match self.kind {
            VoiceKind::Bass => {
                let f = self.freq;
                self.phase1 = (self.phase1 + f * dt) % 1.0;
                self.phase2 = (self.phase2 + (f * 1.003) * dt) % 1.0;
                self.phase3 = (self.phase3 + (f * 0.5) * dt) % 1.0;
                let s1 = (self.phase1 * TAU).sin();
                let tri = 4.0 * (self.phase2 - 0.5).abs() - 1.0;
                let sub = (self.phase3 * TAU).sin();
                0.55 * s1 + 0.30 * tri + 0.22 * sub
            }
            VoiceKind::Harmony => {
                let f = self.freq;
                self.phase1 = (self.phase1 + (f * 0.9975) * dt) % 1.0;
                self.phase2 = (self.phase2 + (f * 1.0025) * dt) % 1.0;
                self.phase3 = (self.phase3 + (f * 2.0) * dt) % 1.0;
                let tri1 = 4.0 * (self.phase1 - 0.5).abs() - 1.0;
                let s2 = (self.phase2 * TAU).sin();
                let h2 = (self.phase3 * TAU).sin() * self.env_a;
                self.env_a *= self.mul_a;
                0.48 * s2 + 0.40 * tri1 + 0.22 * h2
            }
            VoiceKind::Lead => {
                let vib = 1.0 + 0.0022 * (self.age * 5.2 * TAU).sin() * (self.age * 3.0).min(1.0);
                let f = self.freq * vib;
                self.phase1 = (self.phase1 + f * dt) % 1.0;
                self.phase2 = (self.phase2 + (f * 2.0) * dt) % 1.0;
                self.phase3 = (self.phase3 + (f * 3.0) * dt) % 1.0;
                let s1 = (self.phase1 * TAU).sin();
                let s2 = (self.phase2 * TAU).sin() * (0.28 + 0.25 * self.env_a);
                let s3 = (self.phase3 * TAU).sin() * (0.08 * self.env_b);
                self.env_a *= self.mul_a;
                self.env_b *= self.mul_b;
                let warm_tri = 4.0 * (self.phase1 - 0.5).abs() - 1.0;
                0.62 * s1 + 0.18 * warm_tri + s2 + s3
            }
            VoiceKind::DiamondChime => {
                let f = self.freq;
                self.phase1 = (self.phase1 + f * dt) % 1.0;
                self.phase2 = (self.phase2 + (f * 2.002) * dt) % 1.0;
                let s1 = (self.phase1 * TAU).sin();
                let s2 = (self.phase2 * TAU).sin() * self.env_a;
                self.env_a *= self.mul_a;
                0.72 * s1 + 0.35 * s2
            }
            VoiceKind::RockThud => {
                let pitch_drop = self.freq_end + (self.freq - self.freq_end) * self.env_a;
                self.phase1 = (self.phase1 + pitch_drop * dt) % 1.0;
                let thud = (self.phase1 * TAU).sin() * self.env_b;
                self.env_a *= self.mul_a;
                self.env_b *= self.mul_b;
                let n = self.next_noise() * 0.45;
                0.78 * thud + n
            }
            VoiceKind::DeathImpact => {
                let pitch_drop = self.freq_end + (self.freq - self.freq_end) * self.env_a;
                self.phase1 = (self.phase1 + pitch_drop * dt) % 1.0;
                self.env_a *= self.mul_a;
                let boom = (self.phase1 * TAU).sin();
                let n = self.next_noise() * 0.55;
                0.65 * boom + n
            }
            VoiceKind::MonsterCrush => {
                let pitch_drop = self.freq_end + (self.freq - self.freq_end) * self.env_a;
                self.phase1 = (self.phase1 + pitch_drop * dt) % 1.0;
                let tri = 4.0 * (self.phase1 - 0.5).abs() - 1.0;
                let n = self.next_noise() * 0.35 * self.env_b;
                self.env_a *= self.mul_a;
                self.env_b *= self.mul_b;
                0.75 * tri + n
            }
            VoiceKind::TimePulse => {
                let progress = (self.age / self.total.max(1e-4)).clamp(0.0, 1.0);
                let f = self.freq + (self.freq_end - self.freq) * progress;
                self.phase1 = (self.phase1 + f * dt) % 1.0;
                self.phase2 = (self.phase2 + (f * 1.5) * dt) % 1.0;
                0.75 * (self.phase1 * TAU).sin() + 0.25 * (self.phase2 * TAU).sin()
            }
        };

        // One-pole warm low-pass filter with multiplicative envelope decay
        let cutoff = self.lp_cutoff_end + (self.lp_cutoff_start - self.lp_cutoff_end) * self.lp_env;
        self.lp_env *= self.lp_mul;
        let w = TAU * cutoff;
        let alpha = (w / (w + sr)).clamp(0.002, 0.99);
        self.lp_z += alpha * (raw - self.lp_z);

        let sig = self.lp_z * env * self.amp;
        (sig * self.l_gain, sig * self.r_gain)
    }
}

/// Lightweight, warm stereo damped Schroeder reverb (zero audio-thread allocations).
struct WarmReverb {
    comb_l: [Vec<f32>; 4],
    comb_r: [Vec<f32>; 4],
    comb_idx_l: [usize; 4],
    comb_idx_r: [usize; 4],
    comb_damp_l: [f32; 4],
    comb_damp_r: [f32; 4],
    ap_l: [Vec<f32>; 2],
    ap_r: [Vec<f32>; 2],
    ap_idx_l: [usize; 2],
    ap_idx_r: [usize; 2],
}

impl WarmReverb {
    fn new(sample_rate: usize) -> Self {
        let scale = (sample_rate as f32 / 44_100.0).max(0.5);
        let mk = |base: usize| vec![0.0_f32; ((base as f32 * scale) as usize).max(32)];
        Self {
            comb_l: [mk(1116), mk(1188), mk(1277), mk(1356)],
            comb_r: [mk(1139), mk(1211), mk(1300), mk(1379)],
            comb_idx_l: [0; 4],
            comb_idx_r: [0; 4],
            comb_damp_l: [0.0; 4],
            comb_damp_r: [0.0; 4],
            ap_l: [mk(556), mk(441)],
            ap_r: [mk(579), mk(464)],
            ap_idx_l: [0; 2],
            ap_idx_r: [0; 2],
        }
    }

    fn clear(&mut self) {
        for c in &mut self.comb_l {
            c.fill(0.0);
        }
        for c in &mut self.comb_r {
            c.fill(0.0);
        }
        for a in &mut self.ap_l {
            a.fill(0.0);
        }
        for a in &mut self.ap_r {
            a.fill(0.0);
        }
        self.comb_damp_l = [0.0; 4];
        self.comb_damp_r = [0.0; 4];
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        const FEEDBACK: f32 = 0.78;
        const DAMP: f32 = 0.36;
        let mono_in = (in_l + in_r) * 0.25;

        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        for i in 0..4 {
            let il = self.comb_idx_l[i];
            let yl = self.comb_l[i][il];
            self.comb_damp_l[i] = yl * (1.0 - DAMP) + self.comb_damp_l[i] * DAMP;
            self.comb_l[i][il] = mono_in + self.comb_damp_l[i] * FEEDBACK;
            self.comb_idx_l[i] = (il + 1) % self.comb_l[i].len();
            out_l += yl;

            let ir = self.comb_idx_r[i];
            let yr = self.comb_r[i][ir];
            self.comb_damp_r[i] = yr * (1.0 - DAMP) + self.comb_damp_r[i] * DAMP;
            self.comb_r[i][ir] = mono_in + self.comb_damp_r[i] * FEEDBACK;
            self.comb_idx_r[i] = (ir + 1) % self.comb_r[i].len();
            out_r += yr;
        }

        for i in 0..2 {
            let il = self.ap_idx_l[i];
            let bl = self.ap_l[i][il];
            self.ap_l[i][il] = out_l + bl * 0.5;
            out_l = bl - out_l * 0.5;
            self.ap_idx_l[i] = (il + 1) % self.ap_l[i].len();

            let ir = self.ap_idx_r[i];
            let br = self.ap_r[i][ir];
            self.ap_r[i][ir] = out_r + br * 0.5;
            out_r = br - out_r * 0.5;
            self.ap_idx_r[i] = (ir + 1) % self.ap_r[i].len();
        }

        (out_l * 0.32, out_r * 0.32)
    }
}

pub struct WarmSoundscape {
    sample_rate: f32,
    voices: [PolyVoice; MAX_VOICES],
    reverb: WarmReverb,
    pad_target_level: f32,
    pad_level: f32,
    pad_root_freq: f32,
    pad_cur_freq: f32,
    pad_phase_l: [f32; 3],
    pad_phase_r: [f32; 3],
    pad_lfo: f32,
    music_idle_secs: f32,
    pan_toggle: f32,
    seed: u32,
}

impl WarmSoundscape {
    pub fn new(sample_rate: usize) -> Self {
        let sr = sample_rate.max(8_000);
        Self {
            sample_rate: sr as f32,
            voices: [PolyVoice::default(); MAX_VOICES],
            reverb: WarmReverb::new(sr),
            pad_target_level: 0.0,
            pad_level: 0.0,
            pad_root_freq: 130.81,
            pad_cur_freq: 130.81,
            pad_phase_l: [0.0; 3],
            pad_phase_r: [0.0; 3],
            pad_lfo: 0.0,
            music_idle_secs: 10.0,
            pan_toggle: 1.0,
            seed: 0x9E37_79B9,
        }
    }

    #[inline]
    fn pitch_to_hz(pitch: u8) -> f32 {
        (261.626_f64 * 2.0_f64.powf((pitch as f64 - 53.0) / 48.0)) as f32
    }

    fn alloc_voice(&mut self) -> usize {
        for (i, v) in self.voices.iter().enumerate() {
            if !v.active {
                return i;
            }
        }
        let mut oldest_idx = 0;
        let mut oldest_age = -1.0_f32;
        for (i, v) in self.voices.iter().enumerate() {
            if v.age > oldest_age {
                oldest_age = v.age;
                oldest_idx = i;
            }
        }
        oldest_idx
    }

    fn next_seed(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed.max(1)
    }

    fn spawn(&mut self, mut voice: PolyVoice, pan: f32, rate_a: f32, rate_b: f32) {
        let dt = 1.0 / self.sample_rate;
        voice.active = true;
        voice.init_rates(pan, dt, rate_a, rate_b);
        let idx = self.alloc_voice();
        self.voices[idx] = voice;
    }

    pub fn flush_all(&mut self) {
        for v in &mut self.voices {
            if v.active {
                v.hold = 0.0;
                v.attack = 0.0;
                v.decay = 0.0;
                v.release = 0.04;
                v.total = 0.04;
                v.age = 0.0;
                v.sustain *= 0.4;
            }
        }
        self.pad_target_level = 0.0;
        self.music_idle_secs = 10.0;
    }

    pub fn hard_reset(&mut self) {
        for v in &mut self.voices {
            v.active = false;
        }
        self.reverb.clear();
        self.pad_level = 0.0;
        self.pad_target_level = 0.0;
        self.music_idle_secs = 10.0;
    }

    pub fn handle_event(&mut self, ev: &SoundEvent) {
        match ev {
            SoundEvent::Sound {
                channel,
                amplitude,
                pitch,
                duration: _,
            } => self.trigger_sound(*channel, *amplitude, *pitch),
            SoundEvent::FlushAll => self.flush_all(),
            SoundEvent::Flush(_) | SoundEvent::Envelope(_) | SoundEvent::Tick => {}
        }
    }

    fn trigger_sound(&mut self, chan_word: u16, amplitude: i16, pitch: u8) {
        let ch = (chan_word & 3) as usize;

        // Channel 0: Sound effects (full 100% volume)
        if ch == 0 {
            if pitch == 4 && amplitude < 0 {
                let dist_gain = ((-amplitude) as f32 / 15.0).clamp(0.15, 1.0);
                let rng = self.next_seed();
                let pan = ((rng & 0xFF) as f32 / 255.0 - 0.5) * 0.35;
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::RockThud,
                        freq: 118.0,
                        freq_end: 42.0,
                        amp: 0.34 * dist_gain,
                        attack: 0.004,
                        decay: 0.08,
                        sustain: 0.25,
                        hold: 0.02,
                        release: 0.16,
                        lp_cutoff_start: 680.0,
                        lp_cutoff_end: 180.0,
                        rng,
                        ..PolyVoice::default()
                    },
                    pan,
                    16.0,
                    11.0,
                );
            } else if pitch == 6 && amplitude < 0 {
                let rng = self.next_seed();
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::DeathImpact,
                        freq: 145.0,
                        freq_end: 34.0,
                        amp: 0.44,
                        attack: 0.003,
                        decay: 0.12,
                        sustain: 0.35,
                        hold: 0.06,
                        release: 0.38,
                        lp_cutoff_start: 1400.0,
                        lp_cutoff_end: 160.0,
                        rng,
                        ..PolyVoice::default()
                    },
                    0.0,
                    7.5,
                    0.0,
                );
            } else if pitch == 1 && amplitude > 0 {
                let rng = self.next_seed();
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::MonsterCrush,
                        freq: 260.0,
                        freq_end: 58.0,
                        amp: 0.36,
                        attack: 0.004,
                        decay: 0.10,
                        sustain: 0.25,
                        hold: 0.04,
                        release: 0.22,
                        lp_cutoff_start: 1600.0,
                        lp_cutoff_end: 260.0,
                        rng,
                        ..PolyVoice::default()
                    },
                    0.0,
                    12.0,
                    14.0,
                );
            } else if pitch == 10 && amplitude < 0 {
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::TimePulse,
                        freq: 660.0,
                        freq_end: 655.0,
                        amp: 0.20,
                        attack: 0.005,
                        decay: 0.08,
                        sustain: 0.18,
                        hold: 0.01,
                        release: 0.16,
                        lp_cutoff_start: 2200.0,
                        lp_cutoff_end: 900.0,
                        ..PolyVoice::default()
                    },
                    0.0,
                    0.0,
                    0.0,
                );
            }
            return;
        }

        // Diamond pickup chime: ch 3, pitch == 200 (full 100% volume)
        if ch == 3 && pitch == 200 {
            let freqs = [1046.50_f32, 1318.51, 1567.98, 2093.00];
            let pans = [-0.35_f32, 0.25, -0.15, 0.40];
            for (k, (&f, &pan)) in freqs.iter().zip(pans.iter()).enumerate() {
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::DiamondChime,
                        freq: f,
                        freq_end: f,
                        amp: 0.14 / (1.0 + k as f32 * 0.22),
                        attack: 0.004 + k as f32 * 0.016,
                        decay: 0.14,
                        sustain: 0.22,
                        hold: 0.02,
                        release: 0.55 + k as f32 * 0.08,
                        lp_cutoff_start: 5400.0,
                        lp_cutoff_end: 2400.0,
                        ..PolyVoice::default()
                    },
                    pan,
                    6.0,
                    0.0,
                );
            }
            return;
        }

        // Musical notes (balanced at 50% relative to SFX):
        // Ch 1 = Lead melody, Ch 2 = Octave-lower Harmony Pad, Ch 3 = Analog Bass
        let raw_freq = Self::pitch_to_hz(pitch);
        self.music_idle_secs = 0.0;
        self.pad_target_level = 0.038;

        match ch {
            1 => {
                let freq = if raw_freq > 980.0 {
                    raw_freq * 0.5
                } else {
                    raw_freq
                };
                let pan = ((pitch as f32 - 120.0) / 140.0).clamp(-0.28, 0.28);
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::Lead,
                        freq,
                        freq_end: freq,
                        amp: 0.17,
                        attack: 0.008,
                        decay: 0.16,
                        sustain: 0.44,
                        hold: 0.09,
                        release: 0.44,
                        lp_cutoff_start: 4200.0,
                        lp_cutoff_end: 1650.0,
                        ..PolyVoice::default()
                    },
                    pan,
                    9.0,
                    14.0,
                );
            }
            2 => {
                let freq = if raw_freq > 520.0 {
                    raw_freq * 0.25
                } else {
                    raw_freq * 0.5
                };
                self.pan_toggle = -self.pan_toggle;
                let pan = 0.30 * self.pan_toggle;
                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::Harmony,
                        freq,
                        freq_end: freq,
                        amp: 0.12,
                        attack: 0.018,
                        decay: 0.18,
                        sustain: 0.46,
                        hold: 0.10,
                        release: 0.52,
                        lp_cutoff_start: 2400.0,
                        lp_cutoff_end: 880.0,
                        ..PolyVoice::default()
                    },
                    pan,
                    7.0,
                    0.0,
                );
            }
            _ => {
                let freq = if raw_freq > 240.0 {
                    raw_freq * 0.5
                } else {
                    raw_freq
                };
                let mut root = freq;
                while root > 190.0 {
                    root *= 0.5;
                }
                while root < 75.0 {
                    root *= 2.0;
                }
                self.pad_root_freq = root;

                self.spawn(
                    PolyVoice {
                        kind: VoiceKind::Bass,
                        freq,
                        freq_end: freq,
                        amp: 0.17,
                        attack: 0.010,
                        decay: 0.15,
                        sustain: 0.52,
                        hold: 0.09,
                        release: 0.36,
                        lp_cutoff_start: 1200.0,
                        lp_cutoff_end: 420.0,
                        ..PolyVoice::default()
                    },
                    -0.05,
                    0.0,
                    0.0,
                );
            }
        }
    }

    /// Generate one stereo `(left, right)` sample at `sample_rate`.
    pub fn next_stereo_sample(&mut self, sample_rate: f64) -> (f32, f32) {
        let sr = sample_rate as f32;
        let dt = 1.0 / sr;

        let mut dry_l = 0.0_f32;
        let mut dry_r = 0.0_f32;
        for v in &mut self.voices {
            if v.active {
                let (vl, vr) = v.sample(dt, sr);
                dry_l += vl;
                dry_r += vr;
            }
        }

        // Subtle warm stereo ambient pad bed while music is active
        self.music_idle_secs += dt;
        if self.music_idle_secs > 1.2 {
            self.pad_target_level = 0.0;
        }
        let smooth = (dt * 2.2).min(1.0);
        self.pad_level += (self.pad_target_level - self.pad_level) * smooth;
        self.pad_cur_freq += (self.pad_root_freq - self.pad_cur_freq) * (dt * 3.5).min(1.0);

        if self.pad_level > 0.0005 {
            self.pad_lfo = (self.pad_lfo + 0.18 * dt) % 1.0;
            let shimmer = 0.85 + 0.15 * (self.pad_lfo * TAU).sin();
            const RATIOS: [f32; 3] = [1.0, 1.4983, 2.0];
            const WEIGHTS: [f32; 3] = [0.46, 0.30, 0.24];
            let mut pad_l = 0.0_f32;
            let mut pad_r = 0.0_f32;
            for i in 0..3 {
                let det = 0.0028 * (i as f32 + 1.0);
                let base = self.pad_cur_freq * RATIOS[i];
                self.pad_phase_l[i] = (self.pad_phase_l[i] + base * (1.0 - det) * dt) % 1.0;
                self.pad_phase_r[i] = (self.pad_phase_r[i] + base * (1.0 + det) * dt) % 1.0;
                pad_l += (self.pad_phase_l[i] * TAU).sin() * WEIGHTS[i];
                pad_r += (self.pad_phase_r[i] * TAU).sin() * WEIGHTS[i];
            }
            let gain = self.pad_level * shimmer;
            dry_l += pad_l * gain;
            dry_r += pad_r * gain;
        }

        let (wet_l, wet_r) = self.reverb.process(dry_l, dry_r);
        let mix_l = dry_l * 0.78 + wet_l * 0.42;
        let mix_r = dry_r * 0.78 + wet_r * 0.42;

        ((mix_l * 1.15).tanh(), (mix_r * 1.15).tanh())
    }
}
