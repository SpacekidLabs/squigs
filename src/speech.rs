//! Local speech preparation is a worker job. The callback only reads immutable PCM
//! or runs the small vowel/formant primitive below; it never launches a process.
use crate::media::{self, Asset, Content, Prepared};
use std::{
    path::PathBuf,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};

pub enum Job {
    Import(PathBuf, [f32; 2], Option<crate::model::Id>),
    Speak(u64, String),
}
pub enum Reply {
    Imported(Result<Asset, String>, [f32; 2], Option<crate::model::Id>),
    Spoken(u64, Result<Arc<Prepared>, String>),
}
pub struct Worker {
    pub jobs: mpsc::SyncSender<Job>,
    pub replies: mpsc::Receiver<Reply>,
}
impl Default for Worker {
    fn default() -> Self {
        let (jobs, rx) = mpsc::sync_channel(8);
        let (tx, replies) = mpsc::sync_channel(8);
        std::thread::Builder::new()
            .name("squigs-media".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let reply = match job {
                        Job::Import(path, point, target) => {
                            Reply::Imported(Asset::read(&path), point, target)
                        }
                        Job::Speak(key, text) => Reply::Spoken(key, synthesize(&text)),
                    };
                    if tx.send(reply).is_err() {
                        break;
                    }
                }
            })
            .expect("media worker");
        Self { jobs, replies }
    }
}
/// Fred is a classic local macOS voice. It is an opaque speech primitive, not
/// represented as an editable patch. No model, network, or shell command is used.
pub fn synthesize(text: &str) -> Result<Arc<Prepared>, String> {
    if text.trim().is_empty() {
        return Err("Connect a text object or add a SAY line to TTS.".into());
    }
    if text.chars().count() > 2000 {
        return Err("Speech is limited to 2,000 characters per text source.".into());
    }
    if !cfg!(target_os = "macos") {
        return Err("Local text speech currently uses the macOS Fred voice. Numeric vowel synthesis works on every platform.".into());
    }
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("squigs-speech-{}-{serial}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let path = dir.join("voice.wav");
        let mut child = Command::new("/usr/bin/say")
            .args([
                "-v",
                "Fred",
                "-r",
                "175",
                "--file-format=WAVE",
                "--data-format=LEI16@22050",
                "-o",
            ])
            .arg(&path)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        // Brackets are punctuation here, not Apple's embedded speech commands.
        let plain = text.replace(['[', ']'], " ");
        if let Err(error) = child.stdin.take().unwrap().write_all(plain.as_bytes()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error.to_string());
        }
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                if !status.success() {
                    return Err("The local Fred speech voice is unavailable.".into());
                }
                break;
            }
            if start.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Local speech preparation timed out.".into());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        Ok(Arc::new(Prepared {
            side: None,
            waveform: vec![],
            key: media::fingerprint(text.as_bytes()),
            content: media::decode_wav(&bytes)?,
            notice: None,
        }))
    })();
    let _ = std::fs::remove_file(dir.join("voice.wav"));
    let _ = std::fs::remove_dir(dir);
    result
}

#[derive(Default)]
pub struct Voice {
    pub position: f64,
    phase: f32,
    resonators: [[f32; 2]; 3],
    noise: u32,
    grain: f32,
    reset: bool,
    trigger: bool,
    trigger_connected: bool,
    active: bool,
    finished: bool,
}
impl Voice {
    pub fn process(
        &mut self,
        m: &crate::parser::Module,
        pcm: Option<&Prepared>,
        rate: f32,
        playing: bool,
        trigger_connected: bool,
    ) -> f32 {
        if !playing {
            return 0.0;
        }
        if trigger_connected && !self.trigger_connected {
            self.active = false;
        }
        self.trigger_connected = trigger_connected;
        let restart = (m.trigger >= 0.5 && !self.trigger) || (m.reset >= 0.5 && !self.reset);
        self.trigger = m.trigger >= 0.5;
        self.reset = m.reset >= 0.5;
        if restart {
            self.position = if m.speed < 0.0 {
                pcm.map(|p| p.len().saturating_sub(1) as f64).unwrap_or(0.0)
            } else {
                0.0
            };
            self.grain = 0.0;
            self.active = true;
            self.finished = false;
        }
        if trigger_connected && !self.active {
            return 0.0;
        }
        if self.finished && (trigger_connected || m.looping < 0.5) {
            return 0.0;
        }
        if pcm.is_none() && !m.speech.is_empty() {
            return 0.0;
        }
        if let Some(Prepared {
            content:
                Content::Audio {
                    samples,
                    rate: source_rate,
                },
            ..
        }) = pcm
        {
            if samples.is_empty() {
                return 0.0;
            }
            let sample = |at: f64| {
                let i = at.max(0.0) as usize;
                if i >= samples.len() {
                    0.0
                } else {
                    let a = samples[i];
                    a + (samples[(i + 1).min(samples.len() - 1)] - a) * (at.max(0.0).fract() as f32)
                }
            };
            let speed = m.speed.clamp(-8.0, 8.0) as f64;
            let pitch = (m.frequency / 120.0).clamp(0.125, 8.0) as f64;
            let grain_length = 0.04 * *source_rate as f64;
            let a = self.grain as f64;
            let b = (a + 0.5) % 1.0;
            let weight = 0.5 - 0.5 * (a as f32 * std::f32::consts::TAU).cos();
            let value = sample(self.position + (a - 0.5) * grain_length * (pitch - speed)) * weight
                + sample(self.position + (b - 0.5) * grain_length * (pitch - speed))
                    * (1.0 - weight);
            self.grain = (self.grain + 1.0 / (0.04 * rate)).fract();
            self.position += speed * *source_rate as f64 / rate as f64;
            if m.looping >= 0.5 && !trigger_connected {
                self.position = self.position.rem_euclid(samples.len() as f64);
            } else {
                if self.position >= samples.len() as f64 || self.position < 0.0 {
                    self.finished = true;
                    self.active = false;
                }
                self.position = self.position.clamp(0.0, samples.len() as f64);
            }
            return value * m.amplitude;
        }
        // Five inspectable vowel targets: AH, EH, EE, OH, OO. Numeric sources
        // interpolate their formants at audio rate; no phoneme strings in DSP.
        const VOWELS: [[f32; 3]; 5] = [
            [730.0, 1090.0, 2440.0],
            [530.0, 1840.0, 2480.0],
            [270.0, 2290.0, 3010.0],
            [570.0, 840.0, 2410.0],
            [300.0, 870.0, 2240.0],
        ];
        let index = m.phoneme.clamp(0.0, 4.0);
        let a = index as usize;
        let b = (a + 1).min(4);
        self.phase += m.frequency.abs().clamp(20.0, 2000.0) / rate;
        let pulse = if self.phase >= 1.0 {
            self.phase = self.phase.fract();
            1.0
        } else {
            0.0
        };
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let excitation =
            pulse * m.voicing.clamp(0.0, 1.0) + noise * m.breathiness.clamp(0.0, 1.0) * 0.08;
        let mut value = 0.0;
        for i in 0..3 {
            let freq = ((VOWELS[a][i] + (VOWELS[b][i] - VOWELS[a][i]) * index.fract())
                * m.formant.clamp(0.25, 4.0))
            .min(rate * 0.45);
            let radius = (-std::f32::consts::PI * (80.0 + i as f32 * 40.0) / rate).exp();
            let s = &mut self.resonators[i];
            let next = excitation
                + 2.0 * radius * (std::f32::consts::TAU * freq / rate).cos() * s[0]
                - radius * radius * s[1];
            s[1] = s[0];
            s[0] = if next.is_finite() { next } else { 0.0 };
            value += s[0] * (1.0 - radius) * [1.0, 0.6, 0.35][i];
        }
        value * 8.0 * m.amplitude
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn pcm() -> Prepared {
        Prepared {
            side: None,
            waveform: vec![],
            key: 1,
            content: Content::Audio {
                samples: vec![0.5; 4],
                rate: 1000.0,
            },
            notice: None,
        }
    }

    #[test]
    fn triggered_speech_waits_restarts_and_stops_even_with_loop_enabled() {
        let mut voice = Voice::default();
        let mut m = parse("TTS\nSAY hello\nLOOP 1").unwrap();
        let pcm = pcm();
        for _ in 0..8 {
            assert_eq!(voice.process(&m, Some(&pcm), 1000.0, true, true), 0.0);
        }
        m.trigger = 1.0;
        for _ in 0..4 {
            assert!(voice.process(&m, Some(&pcm), 1000.0, true, true) > 0.0);
        }
        for _ in 0..8 {
            assert_eq!(voice.process(&m, Some(&pcm), 1000.0, true, true), 0.0);
        }
        m.trigger = 0.0;
        voice.process(&m, Some(&pcm), 1000.0, true, true);
        m.trigger = 1.0;
        assert!(voice.process(&m, Some(&pcm), 1000.0, true, true) > 0.0);
        assert_eq!(voice.position, 1.0);
        m.trigger = 0.0;
        voice.process(&m, Some(&pcm), 1000.0, true, true);
        m.trigger = 1.0;
        voice.process(&m, Some(&pcm), 1000.0, true, true);
        assert_eq!(voice.position, 1.0);
        assert_eq!(voice.process(&m, Some(&pcm), 1000.0, false, true), 0.0);
        assert_eq!(voice.position, 1.0);
    }

    #[test]
    fn trigger_before_pcm_is_ready_is_retained_and_unpatched_loop_still_plays() {
        let mut voice = Voice::default();
        let mut m = parse("TTS\nSAY hello").unwrap();
        m.trigger = 1.0;
        assert_eq!(voice.process(&m, None, 1000.0, true, true), 0.0);
        m.trigger = 0.0;
        assert!(voice.process(&m, Some(&pcm()), 1000.0, true, true) > 0.0);
        let mut voice = Voice::default();
        for _ in 0..12 {
            assert!(voice.process(&m, Some(&pcm()), 1000.0, true, false) > 0.0);
        }
    }
}
