//! Immutable source data and explicit scalar views. Decoding runs off the audio thread.
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

pub const MAX_ASSET_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_SAMPLES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataType {
    Signal,
    Text,
    Image,
    Audio,
    Bytes,
}
impl DataType {
    pub fn label(self) -> &'static str {
        match self {
            Self::Signal => "Signal · audio rate",
            Self::Text => "Text · indexed characters",
            Self::Image => "Image · indexed pixels",
            Self::Audio => "Audio · samples",
            Self::Bytes => "Bytes · indexed values",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conversion {
    #[default]
    Direct,
    Bipolar,
    MidiHz,
    Gate,
    Phoneme,
    Speech,
    Media,
}
impl Conversion {
    pub const ALL: [Self; 7] = [
        Self::Direct,
        Self::Bipolar,
        Self::MidiHz,
        Self::Gate,
        Self::Phoneme,
        Self::Speech,
        Self::Media,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Direct => "Direct numbers",
            Self::Bipolar => "0…1 → −1…1",
            Self::MidiHz => "MIDI note → Hz",
            Self::Gate => "Threshold 0.5 → gate",
            Self::Phoneme => "0…1 → vowel index",
            Self::Speech => "Text → local speech",
            Self::Media => "Whole picture / text",
        }
    }
    pub fn apply(self, value: f32) -> f32 {
        match self {
            Self::Direct => value,
            Self::Bipolar => value * 2.0 - 1.0,
            Self::MidiHz => 440.0 * 2.0_f32.powf((value.clamp(-128.0, 255.0) - 69.0) / 12.0),
            Self::Gate => (value >= 0.5) as u8 as f32,
            Self::Phoneme => value.clamp(0.0, 1.0) * 4.0,
            Self::Speech | Self::Media => 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub name: String,
    pub source: String,
    #[serde(with = "encoded")]
    pub bytes: Arc<Vec<u8>>,
    #[serde(skip)]
    pub prepared: Option<Arc<Prepared>>,
}
impl PartialEq for Asset {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.source == other.source && self.bytes == other.bytes
    }
}
mod encoded {
    use super::*;
    pub fn serialize<S: serde::Serializer>(value: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(value.as_slice()))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let text = String::deserialize(d)?;
        if text.len() > MAX_ASSET_BYTES.div_ceil(3) * 4 {
            return Err(serde::de::Error::custom("Embedded asset exceeds 128 MB"));
        }
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .map(Arc::new)
            .map_err(serde::de::Error::custom)
    }
}
#[derive(Clone, Debug)]
pub enum Content {
    Audio {
        samples: Vec<f32>,
        rate: f32,
    },
    Image {
        rgba: Vec<u8>,
        width: u32,
        height: u32,
    },
    Text {
        text: String,
        codes: Vec<u32>,
    },
    Bytes(Arc<Vec<u8>>),
}
#[derive(Clone, Debug)]
pub struct Prepared {
    pub key: u64,
    pub content: Content,
    pub notice: Option<String>,
    pub waveform: Vec<[f32; 2]>,
    /// Of a stereo file, half the difference between left and right, as audio of its
    /// own. The content is their mean, so left is the sum of both and right their
    /// difference, and mono is what it always was.
    pub side: Option<Box<Prepared>>,
}
impl PartialEq for Prepared {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl Prepared {
    pub fn data_type(&self) -> DataType {
        match self.content {
            Content::Audio { .. } => DataType::Audio,
            Content::Image { .. } => DataType::Image,
            Content::Text { .. } => DataType::Text,
            Content::Bytes(_) => DataType::Bytes,
        }
    }
    pub fn text(&self) -> Option<&str> {
        if let Content::Text { text, .. } = &self.content {
            Some(text)
        } else {
            None
        }
    }
    pub fn len(&self) -> usize {
        match &self.content {
            Content::Audio { samples, .. } => samples.len(),
            Content::Image { width, height, .. } => (*width as usize) * (*height as usize),
            Content::Text { codes, .. } => codes.len(),
            Content::Bytes(b) => b.len(),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Values: main, red, green, blue, raw code/byte. Images are sampled on normalized X/Y.
    pub fn values(&self, position: f32, y: f32) -> [f32; 5] {
        let pos = position.clamp(0.0, 1.0);
        let index = |len: usize| ((pos * len as f32) as usize).min(len.saturating_sub(1));
        match &self.content {
            Content::Audio { samples, .. } => {
                if samples.is_empty() {
                    return [0.0; 5];
                }
                let at = (pos * samples.len() as f32).min((samples.len() - 1) as f32);
                let i = at as usize;
                let v = samples[i]
                    + (samples[(i + 1).min(samples.len() - 1)] - samples[i]) * at.fract();
                [v, v.abs(), 0.0, 0.0, v]
            }
            Content::Image {
                rgba,
                width,
                height,
            } => {
                let x = index(*width as usize);
                let row = ((y.clamp(0.0, 1.0) * *height as f32) as usize).min(*height as usize - 1);
                let i = (row * *width as usize + x) * 4;
                let a = rgba[i + 3] as f32 / 255.0;
                let r = rgba[i] as f32 / 255.0 * a;
                let g = rgba[i + 1] as f32 / 255.0 * a;
                let b = rgba[i + 2] as f32 / 255.0 * a;
                [
                    0.2126 * r + 0.7152 * g + 0.0722 * b,
                    r,
                    g,
                    b,
                    (r + g + b) / 3.0,
                ]
            }
            Content::Text { codes, .. } => {
                let v = codes.get(index(codes.len())).copied().unwrap_or(0) as f32;
                [v, v / 127.0, 0.0, 0.0, v]
            }
            Content::Bytes(bytes) => {
                let v = bytes.get(index(bytes.len())).copied().unwrap_or(0) as f32;
                [v / 255.0, 0.0, 0.0, 0.0, v]
            }
        }
    }
}
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, b| {
        (hash ^ *b as u64).wrapping_mul(0x100000001b3)
    })
}
impl Asset {
    pub fn read(path: &Path) -> Result<Self, String> {
        let metadata = path.metadata().map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("Select a regular file; folders and devices cannot be imported.".into());
        }
        if metadata.len() > MAX_ASSET_BYTES as u64 {
            return Err("File exceeds the 128 MB import and preview limit. Quick Look can preview larger files.".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_ASSET_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::from_bytes(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path.to_string_lossy().into_owned(),
            bytes,
        )
    }
    pub fn from_bytes(name: String, source: String, bytes: Vec<u8>) -> Result<Self, String> {
        if bytes.len() > MAX_ASSET_BYTES {
            return Err("Import exceeds 128 MB; use a shorter clip or smaller file.".into());
        }
        let mut a = Self {
            name,
            source,
            bytes: Arc::new(bytes),
            prepared: None,
        };
        a.prepare();
        Ok(a)
    }
    pub fn prepare(&mut self) {
        let key = fingerprint(&self.bytes);
        let mut side = None;
        let decoded = decode(&self.bytes, &self.name, &mut side);
        let (content, notice) = match decoded {
            Ok(c) => (c, None),
            Err(e) => (
                Content::Bytes(self.bytes.clone()),
                Some(format!("{e} Showing raw bytes.")),
            ),
        };
        let side = match &content {
            Content::Audio { samples, rate } => side
                .filter(|s| s.len() == samples.len() && s.iter().any(|v| *v != 0.0))
                .map(|samples| {
                    Box::new(Prepared {
                        key,
                        content: Content::Audio {
                            samples,
                            rate: *rate,
                        },
                        notice: None,
                        waveform: vec![],
                        side: None,
                    })
                }),
            _ => None,
        };
        let waveform = if let Content::Audio { samples, .. } = &content {
            samples
                .chunks(samples.len().div_ceil(256).max(1))
                .map(|chunk| {
                    chunk
                        .iter()
                        .fold([0.0_f32; 2], |[lo, hi], v| [lo.min(*v), hi.max(*v)])
                })
                .collect()
        } else {
            vec![]
        };
        self.prepared = Some(Arc::new(Prepared {
            waveform,
            key,
            content,
            notice,
            side,
        }));
    }
}
pub fn text_data(text: &str) -> Arc<Prepared> {
    Arc::new(Prepared {
        side: None,
        waveform: vec![],
        key: fingerprint(text.as_bytes()),
        content: Content::Text {
            text: text.to_owned(),
            codes: text.chars().map(|c| c as u32).collect(),
        },
        notice: None,
    })
}
fn decode(bytes: &[u8], name: &str, side: &mut Option<Vec<f32>>) -> Result<Content, String> {
    let extension = Path::new(name)
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_lowercase();
    if [
        "mp3", "flac", "ogg", "oga", "aif", "aiff", "m4a", "aac", "wav",
    ]
    .contains(&extension.as_str())
    {
        return decode_audio(bytes, &extension, side);
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        return decode_wav_sides(bytes, side);
    }
    if image::guess_format(bytes).is_ok() {
        let mut reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        let img = reader
            .decode()
            .map_err(|e| format!("Image decoder: {e}."))?
            .into_rgba8();
        return Ok(Content::Image {
            width: img.width(),
            height: img.height(),
            rgba: img.into_raw(),
        });
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        if !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Ok(Content::Text {
                text: text.to_owned(),
                codes: text.chars().map(|c| c as u32).collect(),
            });
        }
    }
    Err("No specialized decoder for this file (video/MIDI are not decoded yet).".into())
}
/// Half the difference of two channels; nothing for any other number.
fn difference(frames: &[f32], channels: usize, side: &mut Option<Vec<f32>>) {
    if channels == 2 {
        side.get_or_insert_with(Vec::new)
            .extend(frames.chunks_exact(2).map(|frame| {
                let v = (frame[0] - frame[1]) * 0.5;
                if v.is_finite() {
                    v
                } else {
                    0.0
                }
            }));
    }
}
pub fn decode_wav(bytes: &[u8]) -> Result<Content, String> {
    decode_wav_sides(bytes, &mut None)
}
fn decode_wav_sides(bytes: &[u8], side: &mut Option<Vec<f32>>) -> Result<Content, String> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.sample_rate == 0 || reader.len() as usize > MAX_SAMPLES {
        return Err("Unsupported or oversized WAV".into());
    }
    let raw: Result<Vec<f32>, String> = if spec.sample_format == hound::SampleFormat::Float {
        reader
            .into_samples::<f32>()
            .map(|s| s.map_err(|e| e.to_string()))
            .collect()
    } else {
        let scale = 2.0_f32.powi(spec.bits_per_sample as i32 - 1);
        reader
            .into_samples::<i32>()
            .map(|s| s.map(|v| v as f32 / scale).map_err(|e| e.to_string()))
            .collect()
    };
    let raw = raw?;
    difference(&raw, spec.channels as usize, side);
    let samples = raw
        .chunks_exact(spec.channels as usize)
        .map(|frame| {
            let v = frame.iter().sum::<f32>() / spec.channels as f32;
            if v.is_finite() {
                v
            } else {
                0.0
            }
        })
        .collect();
    Ok(Content::Audio {
        samples,
        rate: spec.sample_rate as f32,
    })
}

fn decode_audio(
    bytes: &[u8],
    extension: &str,
    side: &mut Option<Vec<f32>>,
) -> Result<Content, String> {
    use symphonia::core::{audio::SampleBuffer, errors::Error, io::MediaSourceStream, probe::Hint};
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(extension);
    let mut format = symphonia::default::get_probe()
        .format(&hint, stream, &Default::default(), &Default::default())
        .map_err(|e| format!("Audio decoder: {e}"))?
        .format;
    let track = format.default_track().ok_or("No audio track")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &Default::default())
        .map_err(|e| e.to_string())?;
    let mut samples = Vec::new();
    let mut rate = 0_u32;
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != id {
            continue;
        }
        let audio = decoder.decode(&packet).map_err(|e| e.to_string())?;
        let spec = *audio.spec();
        if rate != 0 && rate != spec.rate {
            return Err("Audio sample rate changes inside the file".into());
        }
        rate = spec.rate;
        let channels = spec.channels.count();
        if channels == 0 || rate == 0 {
            return Err("Invalid audio format".into());
        }
        let mut buffer = SampleBuffer::<f32>::new(audio.capacity() as u64, spec);
        buffer.copy_interleaved_ref(audio);
        let frames = buffer.samples().len() / channels;
        if samples.len() + frames > MAX_SAMPLES {
            return Err(
                "Audio exceeds 32 million mono frames (about 12 minutes at 44.1 kHz).".into(),
            );
        }
        difference(buffer.samples(), channels, side);
        samples.extend(buffer.samples().chunks_exact(channels).map(|frame| {
            let value = frame.iter().sum::<f32>() / channels as f32;
            if value.is_finite() {
                value
            } else {
                0.0
            }
        }));
    }
    if samples.is_empty() {
        return Err("Audio file contains no decoded samples".into());
    }
    Ok(Content::Audio {
        samples,
        rate: rate as f32,
    })
}

#[derive(Clone, Default)]
pub struct Playback {
    position: f64,
    trigger: bool,
    reset: bool,
    trigger_mode: bool,
    active: bool,
    finished: bool,
}
impl Playback {
    pub fn process(
        &mut self,
        data: &Prepared,
        m: &crate::parser::Module,
        rate: f32,
        playing: bool,
        address: bool,
        triggered: bool,
    ) -> [f32; crate::parser::OUTPUTS] {
        use crate::parser::{Kind, Output, OUTPUTS};
        let audio = m.kind == Kind::AudioFile;
        if triggered != self.trigger_mode {
            self.active = !triggered;
            self.finished = false;
            self.trigger_mode = triggered;
        }
        let edge = m.trigger >= 0.5 && !self.trigger;
        let reset = m.reset >= 0.5 && !self.reset;
        self.trigger = m.trigger >= 0.5;
        self.reset = m.reset >= 0.5;
        if playing && (edge || reset) {
            self.position = if m.speed < 0.0 {
                1.0 - f64::EPSILON
            } else {
                0.0
            };
            self.active = true;
            self.finished = false;
        }
        let running = (!triggered || self.active) && !self.finished;
        let raw = if address {
            m.position
        } else {
            m.position + self.position as f32
        };
        let position = if m.looping >= 0.5 {
            raw.rem_euclid(1.0)
        } else {
            raw.clamp(0.0, 1.0)
        };
        let values = data.values(position, m.y);
        let mut ports = [0.0; OUTPUTS];
        ports[0] = if audio && (!playing || !running) {
            0.0
        } else {
            values[0] * m.amplitude
        };
        ports[Output::Red as usize] = values[1];
        ports[Output::Green as usize] = values[2];
        ports[Output::Blue as usize] = values[3];
        ports[Output::Raw as usize] = values[4];
        ports[Output::Envelope as usize] = ports[0].abs();
        ports[Output::Phase as usize] = position;
        if playing && !address && (running || !audio) {
            let scan = match &data.content {
                Content::Audio { samples, rate } => *rate / samples.len().max(1) as f32,
                Content::Text { codes, .. } => 8.0 / codes.len().max(1) as f32,
                Content::Bytes(b) => 8.0 / b.len().max(1) as f32,
                _ => 0.25,
            };
            self.position += (m.speed.clamp(-64.0, 64.0) * scan / rate) as f64;
            if m.looping >= 0.5 {
                self.position = self.position.rem_euclid(1.0);
            } else if (m.speed >= 0.0 && m.position as f64 + self.position >= 1.0)
                || (m.speed < 0.0 && m.position as f64 + self.position < 0.0)
            {
                self.position = self.position.clamp(0.0, 1.0);
                self.finished = audio;
                self.active = false;
            }
        }
        ports
    }
}

#[cfg(test)]
mod playback_tests {
    use super::*;
    use crate::{
        model::{Drawing, Endpoint, Project, INK},
        parser::{Kind, Module, Output},
    };
    #[test]
    fn clock_trigger_waits_retriggers_and_finishes_one_shot() {
        let data = Prepared {
            key: 1,
            content: Content::Audio {
                samples: vec![0.1, 0.2, 0.3],
                rate: 1000.0,
            },
            notice: None,
            waveform: vec![],
            side: None,
        };
        let mut m = Module::new(Kind::AudioFile);
        m.looping = 0.0;
        let mut player = Playback::default();
        assert_eq!(player.process(&data, &m, 1000.0, true, false, true)[0], 0.0);
        m.trigger = 1.0;
        assert!((player.process(&data, &m, 1000.0, true, false, true)[0] - 0.1).abs() < 1e-6);
        assert!((player.process(&data, &m, 1000.0, true, false, true)[0] - 0.2).abs() < 1e-6);
        player.process(&data, &m, 1000.0, true, false, true);
        assert_eq!(player.process(&data, &m, 1000.0, true, false, true)[0], 0.0);
        m.trigger = 0.0;
        player.process(&data, &m, 1000.0, true, false, true);
        m.trigger = 1.0;
        assert!((player.process(&data, &m, 1000.0, true, false, true)[0] - 0.1).abs() < 1e-6);
    }
    #[test]
    fn ordinary_canvas_text_becomes_speech_only_when_connected() {
        let mut p = Project::empty();
        let words = p.add(
            Drawing::Text {
                position: [0.0; 2],
                text: "Hello world, with spaces.".into(),
            },
            INK,
        );
        let tts = p.add(
            Drawing::Rectangle {
                position: [100.0; 2],
                size: [140.0; 2],
                text: "TTS\nLocal fallback words".into(),
            },
            INK,
        );
        assert_eq!(crate::graph::Graph::from_project(&p).nodes.len(), 1);
        let wire = p.add(
            Drawing::Arrow {
                from: Endpoint {
                    position: [0.0; 2],
                    attached: Some(words),
                    output: Output::Main,
                    parameter: None,
                },
                to: Endpoint {
                    position: [100.0; 2],
                    attached: Some(tts),
                    output: Output::Main,
                    parameter: None,
                },
            },
            INK,
        );
        crate::graph::interpret_new_connection(&mut p, wire);
        let graph = crate::graph::Graph::from_project(&p);
        assert!(graph.warnings.is_empty());
        assert_eq!(
            graph
                .nodes
                .iter()
                .find(|n| n.id == tts)
                .unwrap()
                .module
                .speech
                .as_ref(),
            "Hello world, with spaces."
        );
        assert_eq!(
            crate::parser::parse("TTS\nHello world.")
                .unwrap()
                .speech
                .as_ref(),
            "Hello world."
        );
    }
    #[test]
    fn audio_larger_than_old_limit_decodes_with_cached_waveform() {
        let mut data = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(
                &mut data,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 44100,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for _ in 0..2_200_000 {
                writer.write_sample::<i16>(1000).unwrap();
            }
            writer.finalize().unwrap();
        }
        let asset = Asset::from_bytes("long.wav".into(), String::new(), data.into_inner()).unwrap();
        let prepared = asset.prepared.unwrap();
        assert_eq!(prepared.data_type(), DataType::Audio);
        assert_eq!(prepared.len(), 2_200_000);
        assert!(!prepared.waveform.is_empty());
        assert!(prepared.waveform.len() <= 256);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_preserve_text_and_unknown_bytes() {
        let a = Asset::from_bytes(
            "words.txt".into(),
            "missing/original.txt".into(),
            "Hi 🌊".as_bytes().to_vec(),
        )
        .unwrap();
        assert_eq!(
            a.prepared.as_ref().unwrap().values(1.0, 0.0)[0],
            '🌊' as u32 as f32
        );
        let json = serde_json::to_string(&a).unwrap();
        let mut restored: Asset = serde_json::from_str(&json).unwrap();
        restored.prepare();
        assert_eq!(a, restored);
        assert_eq!(restored.prepared.unwrap().text(), Some("Hi 🌊"));
        let binary = Asset::from_bytes("unknown.bin".into(), "".into(), vec![0, 128, 255]).unwrap();
        assert_eq!(binary.prepared.unwrap().values(1.0, 0.0)[0], 1.0);
    }
    #[test]
    fn pixels_have_deterministic_rgb_and_brightness() {
        let d = Prepared {
            side: None,
            waveform: vec![],
            key: 0,
            content: Content::Image {
                rgba: vec![255, 0, 0, 255, 0, 255, 0, 255],
                width: 2,
                height: 1,
            },
            notice: None,
        };
        assert!((d.values(0.0, 0.0)[0] - 0.2126).abs() < 1e-6);
        assert_eq!(d.values(1.0, 0.0)[2], 1.0);
        assert_eq!(Conversion::MidiHz.apply(69.0), 440.0);
        assert_eq!(Conversion::Phoneme.apply(1.0), 4.0);
    }
    #[test]
    fn media_demo_roundtrips_with_explicit_speech_routing() {
        let p = crate::model::Project::media_board();
        let p = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        let g = crate::graph::Graph::from_project(&p);
        assert!(g.warnings.is_empty(), "{:?}", g.warnings);
        assert!(g
            .nodes
            .iter()
            .any(|n| n.module.speech.contains("Turn your ideas")));
        assert!(g.edges.iter().any(|e| e.conversion == Conversion::Speech));
    }
}
