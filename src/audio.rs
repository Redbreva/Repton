//! Authentic BBC Micro SN76489 & MOS SOUND/ENVELOPE synthesizer via `cpal`.
//!
//! Emulates the BBC Micro's 4-channel SN76489 sound chip (channel 0 = noise,
//! channels 1..=3 = square wave tone) and MOS OSWORD 7 (SOUND) / OSWORD 8 (ENVELOPE)
//! clocked at 100 Hz.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::assets::ENVELOPE_1;
use crate::soundscape::WarmSoundscape;

const MASTER: f32 = 0.20;

#[inline]
fn signed_byte(v: u8) -> i32 {
    (v as i8) as i32
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum SoundEvent {
    Sound {
        channel: u16,
        amplitude: i16,
        pitch: u8,
        duration: u8,
    },
    Envelope([u8; 14]),
    Flush(usize),
    FlushAll,
    Tick,
}

#[derive(Clone)]
struct Channel {
    queue: VecDeque<(i32, u8, u8)>, // (amplitude, pitch, duration)
    playing: bool,
    level: i32,
    pitch: u8,
    ticks_left: i32, // in 1/100 s; -1 = forever, -2 = release linger
    env: Option<[u8; 13]>,
    env_amp: i32,
    env_phase: u8,
    env_wait: u8,
    env_section: usize,
    env_steps: u8,
    base_pitch: u8,
    // Real-time synthesis state
    phase: f64,
    lfsr: u16,
    noise_bit: bool,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            queue: VecDeque::new(),
            playing: false,
            level: 0,
            pitch: 0,
            ticks_left: 0,
            env: None,
            env_amp: 0,
            env_phase: 0,
            env_wait: 0,
            env_section: 0,
            env_steps: 0,
            base_pitch: 0,
            phase: 0.0,
            lfsr: 0x4000,
            noise_bit: true,
        }
    }
}

pub struct BbcSoundState {
    ch: [Channel; 4],
    envelopes: HashMap<u8, [u8; 13]>,
    tick_acc: f64,
    hires: bool,
    warm: WarmSoundscape,
}

impl Default for BbcSoundState {
    fn default() -> Self {
        Self::new()
    }
}

impl BbcSoundState {
    pub fn new() -> Self {
        let mut s = Self {
            ch: Default::default(),
            envelopes: HashMap::new(),
            tick_acc: 0.0,
            hires: false,
            warm: WarmSoundscape::new(48_000),
        };
        s.envelope(&ENVELOPE_1);
        s
    }

    pub fn set_hires(&mut self, enabled: bool) {
        if self.hires == enabled {
            return;
        }
        self.hires = enabled;
        // Cleanly silence the outgoing engine so no notes linger across mode switches
        for n in 0..4 {
            self.flush(n);
        }
        self.warm.hard_reset();
    }

    pub fn handle_event(&mut self, ev: &SoundEvent) {
        if self.hires || matches!(ev, SoundEvent::FlushAll) {
            self.warm.handle_event(ev);
        }
        match ev {
            SoundEvent::Sound {
                channel,
                amplitude,
                pitch,
                duration,
            } => self.sound(*channel, *amplitude, *pitch, *duration),
            SoundEvent::Envelope(p) => self.envelope(p),
            SoundEvent::Flush(n) => self.flush(*n),
            SoundEvent::FlushAll => {
                for n in 0..4 {
                    self.flush(n);
                }
            }
            SoundEvent::Tick => self.tick(),
        }
    }

    fn envelope(&mut self, p: &[u8; 14]) {
        let mut params = [0u8; 13];
        params.copy_from_slice(&p[1..14]);
        self.envelopes.insert(p[0], params);
    }

    fn sound(&mut self, chan_word: u16, amplitude: i16, pitch: u8, duration: u8) {
        let n = (chan_word & 3) as usize;
        let amp = amplitude as i32;
        {
            let c = &mut self.ch[n];
            if (chan_word & 0x10) != 0 {
                c.queue.clear();
                c.playing = false;
            }
            if c.queue.len() < 5 {
                c.queue.push_back((amp, pitch, duration));
            }
        }
        if !self.ch[n].playing {
            self.next(n);
        }
    }

    fn flush(&mut self, n: usize) {
        if n < 4 {
            let c = &mut self.ch[n];
            c.queue.clear();
            c.playing = false;
            c.level = 0;
        }
    }

    fn next(&mut self, n: usize) {
        let Some((amp, pitch, duration)) = self.ch[n].queue.pop_front() else {
            return;
        };
        let env = if amp > 0 {
            self.envelopes.get(&(amp as u8)).copied()
        } else {
            None
        };
        let c = &mut self.ch[n];
        c.playing = true;
        c.pitch = pitch;
        c.base_pitch = pitch;
        c.ticks_left = if duration == 255 {
            -1
        } else {
            (duration as i32) * 5
        };
        if let Some(e) = env {
            c.env = Some(e);
            c.env_amp = 0;
            c.env_phase = 0;
            c.env_wait = 0;
            c.env_section = 0;
            c.env_steps = 0;
            c.level = 0;
        } else {
            c.env = None;
            c.level = (-amp).clamp(0, 15);
        }
    }

    fn tick(&mut self) {
        for n in 0..4 {
            if !self.ch[n].playing {
                continue;
            }
            if self.ch[n].env.is_some() {
                Self::envelope_step(&mut self.ch[n]);
            }
            if self.ch[n].ticks_left > 0 {
                self.ch[n].ticks_left -= 1;
                if self.ch[n].ticks_left == 0 {
                    if !self.ch[n].queue.is_empty() {
                        self.next(n);
                    } else if self.ch[n].env.is_some() {
                        self.ch[n].env_phase = 3;
                        self.ch[n].ticks_left = -2;
                    } else {
                        self.ch[n].playing = false;
                        self.ch[n].level = 0;
                    }
                }
            } else if self.ch[n].ticks_left == -2 && self.ch[n].env_amp <= 0 {
                self.ch[n].playing = false;
                self.ch[n].level = 0;
            }
        }
    }

    fn envelope_step(c: &mut Channel) {
        let Some(e) = c.env else { return };
        let step_len = (e[0] & 0x7F).max(1);
        c.env_wait += 1;
        if c.env_wait < step_len {
            return;
        }
        c.env_wait = 0;
        if c.env_section < 3 {
            c.pitch = (c.pitch as i32 + signed_byte(e[1 + c.env_section])) as u8;
            c.env_steps += 1;
            while c.env_section < 3 && c.env_steps >= e[4 + c.env_section] {
                c.env_section += 1;
                c.env_steps = 0;
            }
            if c.env_section == 3 && (e[0] & 0x80) == 0 {
                c.env_section = 0;
                c.pitch = c.base_pitch;
                while c.env_section < 3 && e[4 + c.env_section] == 0 {
                    c.env_section += 1;
                }
            }
        }
        let aa = signed_byte(e[7]);
        let ad = signed_byte(e[8]);
        let as_ = signed_byte(e[9]);
        let ar = signed_byte(e[10]);
        let ala = e[11] as i32;
        let ald = e[12] as i32;
        match c.env_phase {
            0 => {
                c.env_amp += aa;
                if (aa > 0 && c.env_amp >= ala) || (aa <= 0 && c.env_amp <= ala) {
                    c.env_amp = ala;
                    c.env_phase = 1;
                }
            }
            1 => {
                c.env_amp += ad;
                if (ad < 0 && c.env_amp <= ald) || (ad > 0 && c.env_amp >= ald) || ad == 0 {
                    if ad != 0 {
                        c.env_amp = ald;
                    }
                    c.env_phase = 2;
                }
            }
            2 => c.env_amp += as_,
            _ => c.env_amp += ar,
        }
        c.env_amp = c.env_amp.clamp(0, 126);
        c.level = c.env_amp >> 3;
    }

    #[inline]
    fn divider(pitch: u8) -> f64 {
        let freq = 261.626_f64 * 2.0_f64.powf((pitch as f64 - 53.0) / 48.0);
        (4_000_000.0 / (32.0 * freq)).round().clamp(1.0, 1023.0)
    }

    fn next_sample(&mut self, sample_rate: f64) -> f32 {
        // Advance internal 100 Hz BBC MOS sound tick cleanly in audio thread
        self.tick_acc += 100.0 / sample_rate;
        while self.tick_acc >= 1.0 {
            self.tick_acc -= 1.0;
            self.tick();
        }

        let mut mix = 0.0_f32;
        let ch1_pitch = self.ch[1].pitch;

        for n in 0..4 {
            let c = &mut self.ch[n];
            if !c.playing || c.level <= 0 {
                continue;
            }
            let is_music = n > 0 && !(n == 3 && c.base_pitch == 200);
            let role_scale = if is_music { 0.5 } else { 1.0 };
            let vol = MASTER * role_scale * 10.0_f32.powf(-(15 - c.level) as f32 / 10.0);
            let wave = if n == 0 {
                let rate = c.pitch & 3;
                let white = (c.pitch & 4) != 0;
                if rate == 3 && !white {
                    let d = Self::divider(ch1_pitch);
                    let freq = 4_000_000.0 / (32.0 * d) / 15.0;
                    c.phase = (c.phase + freq / sample_rate) % 1.0;
                    if c.phase < (1.0 / 15.0) { 1.0 } else { -1.0 }
                } else {
                    let shift_hz = if rate == 3 {
                        4_000_000.0 / (32.0 * Self::divider(ch1_pitch))
                    } else {
                        4_000_000.0 / 512.0 / ((1u32 << rate) as f64)
                    };
                    c.phase += shift_hz / sample_rate;
                    while c.phase >= 1.0 {
                        c.phase -= 1.0;
                        let bit = c.lfsr & 1;
                        c.noise_bit = bit != 0;
                        let fb = if white { (c.lfsr ^ (c.lfsr >> 1)) & 1 } else { bit };
                        c.lfsr = (c.lfsr >> 1) | (fb << 14);
                    }
                    if c.noise_bit { 1.0 } else { -1.0 }
                }
            } else {
                let d = Self::divider(c.pitch);
                let freq = 4_000_000.0 / (32.0 * d);
                c.phase = (c.phase + freq / sample_rate) % 1.0;
                if c.phase < 0.5 { 1.0 } else { -1.0 }
            };
            mix += wave * vol;
        }
        mix.clamp(-1.0, 1.0)
    }

    pub fn next_stereo_sample(&mut self, sample_rate: f64) -> (f32, f32) {
        if self.hires {
            self.warm.next_stereo_sample(sample_rate)
        } else {
            let s = self.next_sample(sample_rate);
            (s, s)
        }
    }
}

pub struct BbcAudio {
    pub state: Arc<Mutex<BbcSoundState>>,
    _stream: Option<cpal::Stream>,
}

impl BbcAudio {
    pub fn start() -> Self {
        let state = Arc::new(Mutex::new(BbcSoundState::new()));
        let stream = Self::try_open_stream(Arc::clone(&state));
        Self {
            state,
            _stream: stream,
        }
    }

    fn try_open_stream(state: Arc<Mutex<BbcSoundState>>) -> Option<cpal::Stream> {
        let host = cpal::default_host();
        let device = match host.default_output_device() {
            Some(d) => d,
            None => {
                eprintln!("[audio] No default output device found");
                return None;
            }
        };
        let supported = match device.default_output_config() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[audio] Failed to query default output config: {e}");
                return None;
            }
        };
        let sample_format = supported.sample_format();
        let sample_rate = supported.sample_rate().0 as f64;
        let channels = supported.channels() as usize;
        let config: cpal::StreamConfig = supported.into();

        if let Ok(mut st) = state.lock() {
            st.warm = WarmSoundscape::new(sample_rate as usize);
        }

        let err_fn = |err| eprintln!("[audio] Output stream error: {err}");

        let stream_res = match sample_format {
            cpal::SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    Self::fill_buffer(&state, data, channels, sample_rate, |s| s);
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    Self::fill_buffer(&state, data, channels, sample_rate, |s| {
                        (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
                    });
                },
                err_fn,
                None,
            ),
            cpal::SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    Self::fill_buffer(&state, data, channels, sample_rate, |s| {
                        ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32) as u16
                    });
                },
                err_fn,
                None,
            ),
            other => {
                eprintln!("[audio] Unsupported sample format: {:?}", other);
                return None;
            }
        };

        let stream = match stream_res {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[audio] Failed to build output stream: {e}");
                return None;
            }
        };
        if let Err(e) = stream.play() {
            eprintln!("[audio] Failed to start output stream: {e}");
            return None;
        }
        Some(stream)
    }

    fn fill_buffer<T: Copy + Default>(
        state: &Arc<Mutex<BbcSoundState>>,
        data: &mut [T],
        channels: usize,
        sample_rate: f64,
        convert: impl Fn(f32) -> T,
    ) {
        let mut st = match state.lock() {
            Ok(g) => g,
            Err(_) => {
                data.fill(T::default());
                return;
            }
        };
        for frame in data.chunks_mut(channels) {
            let (l, r) = st.next_stereo_sample(sample_rate);
            if channels == 1 {
                frame[0] = convert((l + r) * 0.5);
            } else {
                let lv = convert(l);
                let rv = convert(r);
                for (ch_idx, sample) in frame.iter_mut().enumerate() {
                    *sample = if ch_idx % 2 == 0 { lv } else { rv };
                }
            }
        }
    }

    pub fn set_hires(&self, enabled: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.set_hires(enabled);
        }
    }

    pub fn push(&self, ev: SoundEvent) {
        if let Ok(mut st) = self.state.lock() {
            st.handle_event(&ev);
        }
    }

    pub fn sound(&self, channel: u16, amplitude: i16, pitch: u8, duration: u8) {
        self.push(SoundEvent::Sound {
            channel,
            amplitude,
            pitch,
            duration,
        });
    }

    pub fn flush_all(&self) {
        self.push(SoundEvent::FlushAll);
    }
}
