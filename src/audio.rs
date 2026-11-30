//! The audio thread owns DSP state. Graphs are built on the UI thread, delivered
//! through bounded queues, and retired back to the UI thread for destruction.
use crate::{
    drawn::{self, Table},
    graph::Graph,
    model::Id,
    parser::{Kind, Module, Output, Param, OUTPUTS},
    shaper::{Curve, Shaper},
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crossbeam_queue::ArrayQueue;
use std::f32::consts::{PI, TAU};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering},
    Arc,
};

pub const TRACE: usize = 256;
pub struct Monitor {
    /// One atomic snapshot: MIDI note + 1 in low byte, velocity in next byte; zero releases.
    pub keyboard: AtomicU32,
    /// All held keys, for poly voices, and how hard each was struck.
    held: [AtomicU64; 2],
    velocities: [AtomicU8; 128],
    pub media: Option<ArrayQueue<crate::live_media::Frame>>,
    pub samples: [AtomicU32; TRACE],
    pub cursor: AtomicUsize,
    pub stride: AtomicUsize,
    pub output: AtomicUsize,
    pub values: [AtomicU32; OUTPUTS],
    pub parameters: [AtomicU32; crate::parser::PARAMS],
    /// Average processing time of this box in nanoseconds per sample.
    cost: AtomicU32,
    /// Highest level of each output since it was last taken.
    peaks: [AtomicU32; OUTPUTS],
}
impl Default for Monitor {
    fn default() -> Self {
        Self {
            keyboard: AtomicU32::new(0),
            held: Default::default(),
            velocities: std::array::from_fn(|_| AtomicU8::new(0)),
            media: None,
            samples: std::array::from_fn(|_| AtomicU32::new(0)),
            cursor: AtomicUsize::new(0),
            stride: AtomicUsize::new(256),
            output: AtomicUsize::new(0),
            values: std::array::from_fn(|_| AtomicU32::new(0)),
            parameters: std::array::from_fn(|_| AtomicU32::new(0)),
            cost: AtomicU32::new(0),
            peaks: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}
impl Monitor {
    /// The highest absolute value since the last call, while the engine is watched.
    pub fn take_peak(&self, port: Output) -> f32 {
        f32::from_bits(self.peaks[port as usize].swap(0, Ordering::Relaxed))
    }
    pub fn cost(&self) -> f32 {
        f32::from_bits(self.cost.load(Ordering::Relaxed))
    }
    pub fn play_note(&self, note: Option<u8>, velocity: f32) {
        let packed = note
            .map(|n| {
                (n.min(127) as u32 + 1) | (((velocity.clamp(0.0, 1.0) * 127.0).round() as u32) << 8)
            })
            .unwrap_or(0);
        self.keyboard.store(packed, Ordering::Relaxed);
    }

    /// All notes held now; a single one is also played with `play_note`.
    pub fn hold(&self, notes: impl Iterator<Item = (u8, f32)>) {
        let mut held = [0u64; 2];
        for (note, velocity) in notes {
            let note = note.min(127);
            held[note as usize / 64] |= 1 << (note % 64);
            let velocity = (velocity.clamp(0.0, 1.0) * 255.0).round() as u8;
            self.velocities[note as usize].store(velocity, Ordering::Relaxed);
        }
        for (shared, held) in self.held.iter().zip(held) {
            shared.store(held, Ordering::Release);
        }
    }
    fn keys(&self) -> [u64; 2] {
        [
            self.held[0].load(Ordering::Acquire),
            self.held[1].load(Ordering::Acquire),
        ]
    }
    fn velocity(&self, note: u8) -> f32 {
        self.velocities[note as usize & 127].load(Ordering::Relaxed) as f32 / 255.0
    }
    pub fn value(&self, port: Output) -> f32 {
        f32::from_bits(self.values[port as usize].load(Ordering::Relaxed))
    }
    pub fn parameter(&self, param: Param) -> f32 {
        f32::from_bits(self.parameters[param as usize].load(Ordering::Relaxed))
    }
}

const METER_EVERY: usize = 101;
/// Corner of the DC removal at the output.
const OUTPUT_DC_HZ: f32 = 5.0;
const TRANSPORT_PLAYING: usize = 1;
const TRANSPORT_RESTART: usize = 2;

pub struct Shared {
    pub capture: Arc<crate::recording::Capture>,
    pending: ArrayQueue<Engine>,
    retired: ArrayQueue<Engine>,
    transport: AtomicUsize,
    pub gate: AtomicBool,
    pub failed: AtomicBool,
    pub level: AtomicU32,
    /// Listening gain; recordings are taken before it.
    volume: AtomicU32,
    /// Smoothed share of the available time used by the callback.
    load: AtomicU32,
    /// Buffers that took longer than they last.
    dropouts: AtomicUsize,
    watch: AtomicBool,
    pub scope: [AtomicU32; 96],
}
impl Default for Shared {
    fn default() -> Self {
        Self {
            capture: Arc::new(crate::recording::Capture::new()),
            pending: ArrayQueue::new(2),
            retired: ArrayQueue::new(4),
            transport: AtomicUsize::new(0),
            gate: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            level: AtomicU32::new(0),
            volume: AtomicU32::new(1.0f32.to_bits()),
            load: AtomicU32::new(0),
            dropouts: AtomicUsize::new(0),
            watch: AtomicBool::new(false),
            scope: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }
}

impl Shared {
    fn set_playing(&self, playing: bool) {
        // One atomic command prevents a callback from observing Play without
        // its reset, even if Stop and Play both arrive between audio buffers.
        let _ = self
            .transport
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |state| {
                Some(if playing {
                    state
                        | TRANSPORT_PLAYING
                        | if state & TRANSPORT_PLAYING == 0 {
                            TRANSPORT_RESTART
                        } else {
                            0
                        }
                } else {
                    (state & !TRANSPORT_PLAYING) | TRANSPORT_RESTART
                })
            });
    }
    fn take_transport(&self) -> (bool, bool) {
        let state = self
            .transport
            .fetch_and(!TRANSPORT_RESTART, Ordering::Relaxed);
        (
            state & TRANSPORT_PLAYING != 0,
            state & TRANSPORT_RESTART != 0,
        )
    }
}

pub struct Audio {
    pub shared: Arc<Shared>,
    pub sample_rate: f32,
    pub device_name: String,
    /// Whether this is the device that was asked for, rather than the default.
    pub chosen: bool,
    _stream: cpal::Stream,
    monitors: std::cell::RefCell<std::collections::HashMap<Id, Arc<Monitor>>>,
}
impl Audio {
    /// Opens the device called `wanted`. Without one, or when it isn't connected,
    /// opens the system default.
    pub fn open_on(wanted: Option<&str>) -> Result<Self, String> {
        let host = cpal::default_host();
        let mut listed: Vec<_> = match (wanted, host.output_devices()) {
            (Some(_), Ok(devices)) => devices.collect(),
            _ => vec![],
        };
        let names: Vec<_> = listed
            .iter()
            .map(|d| d.name().unwrap_or_default())
            .collect();
        if let Some(i) = find_device(&names, wanted) {
            if let Ok(audio) = Self::start(listed.swap_remove(i), true) {
                return Ok(audio);
            }
        }
        let device = host
            .default_output_device()
            .ok_or("No audio output device. Connect one and retry.")?;
        Self::start(device, false)
    }
    fn start(device: cpal::Device, chosen: bool) -> Result<Self, String> {
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let shared = Arc::new(Shared::default());
        let sr = config.sample_rate().0 as f32;
        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => stream::<f32>(&device, &config.into(), shared.clone()),
            cpal::SampleFormat::F64 => stream::<f64>(&device, &config.into(), shared.clone()),
            cpal::SampleFormat::I16 => stream::<i16>(&device, &config.into(), shared.clone()),
            cpal::SampleFormat::U16 => stream::<u16>(&device, &config.into(), shared.clone()),
            cpal::SampleFormat::I32 => stream::<i32>(&device, &config.into(), shared.clone()),
            format => return Err(format!("Unsupported output sample format: {format:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            shared,
            sample_rate: sr,
            device_name: device.name().unwrap_or_else(|_| "Default output".into()),
            chosen,
            _stream: stream,
            monitors: Default::default(),
        })
    }
    pub fn update(&self, graph: &Graph) {
        self.collect();
        let mut engine = Engine::new(graph, self.sample_rate);
        let mut monitors = self.monitors.borrow_mut();
        let mut next = std::collections::HashMap::new();
        for voice in &mut engine.voices {
            if let Some(previous) = monitors.get(&voice.id) {
                if previous.media.is_some() == voice.monitor.media.is_some() {
                    voice.monitor = previous.clone();
                }
            }
            next.insert(voice.id, voice.monitor.clone());
        }
        *monitors = next;
        if let Err(engine) = self.shared.pending.push(engine) {
            self.shared.pending.pop();
            let _ = self.shared.pending.push(engine);
        }
    }
    pub fn monitor(&self, id: Id) -> Option<Arc<Monitor>> {
        self.monitors.borrow().get(&id).cloned()
    }
    pub fn restart(&self) {
        self.shared
            .transport
            .fetch_or(TRANSPORT_RESTART, Ordering::Relaxed);
    }
    pub fn collect(&self) {
        while self.shared.retired.pop().is_some() {}
    }
    pub fn play(&self, playing: bool) {
        self.shared.set_playing(playing);
    }
    pub fn gate(&self, gate: bool) {
        self.shared.gate.store(gate, Ordering::Relaxed);
    }
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }
    /// Share of the available time the sound takes, 0–1 (above 1 drops out).
    pub fn load(&self) -> f32 {
        f32::from_bits(self.shared.load.load(Ordering::Relaxed))
    }
    pub fn dropouts(&self) -> usize {
        self.shared.dropouts.load(Ordering::Relaxed)
    }
    /// Whether cables show their signals.
    pub fn watch(&self, watch: bool) {
        self.shared.watch.store(watch, Ordering::Relaxed);
    }
    pub fn set_volume(&self, gain: f32) {
        self.shared.volume.store(gain.to_bits(), Ordering::Relaxed);
    }
}

/// Names of the connected output devices.
pub fn devices() -> Vec<String> {
    let mut names: Vec<_> = cpal::default_host()
        .output_devices()
        .map(|devices| devices.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default();
    names.sort();
    names.dedup();
    names
}
fn find_device(names: &[String], wanted: Option<&str>) -> Option<usize> {
    wanted.and_then(|wanted| names.iter().position(|name| name == wanted))
}

/// Time used by each callback against the time its buffer lasts.
#[derive(Default)]
struct LoadMeter {
    load: f32,
}
impl LoadMeter {
    /// Returns the smoothed load and whether this buffer came too late. Smoothed over
    /// about 0.3 s whatever the buffer size.
    fn buffer(&mut self, took: f32, lasts: f32) -> (f32, bool) {
        let lasts = lasts.max(1e-6);
        let load = took / lasts;
        self.load += (1.0 - (-lasts / 0.3).exp()) * (load - self.load);
        (self.load, load > 1.0)
    }
}

/// Master volume with a 15 ms ramp, so moving it makes no steps.
struct Volume {
    gain: f32,
    smoothing: f32,
}
impl Volume {
    fn new(gain: f32, rate: f32) -> Self {
        Self {
            gain,
            smoothing: 1.0 - (-1.0 / (rate * 0.015)).exp(),
        }
    }
    fn next(&mut self, target: f32) -> f32 {
        self.gain += self.smoothing * (target - self.gain);
        self.gain
    }
}

fn stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut engine = Engine::new(&Graph::default(), config.sample_rate.0 as f32);
    let error = shared.clone();
    let mut meter = LoadMeter::default();
    engine.metering = true;
    let rate = config.sample_rate.0 as f32;
    let mut volume = Volume::new(f32::from_bits(shared.volume.load(Ordering::Relaxed)), rate);
    let mut scope_index = 0;
    let mut scope_clock = 0;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let start = std::time::Instant::now();
            // Never drop a graph or allocate on this callback. If the UI is behind,
            // retain the current graph until it has collected a retired one.
            if !shared.retired.is_full() {
                if let Some(mut next) = shared.pending.pop() {
                    next.inherit(&mut engine);
                    let old = std::mem::replace(&mut engine, next);
                    // Only this producer pushes to retired; capacity was checked above.
                    if let Err(old) = shared.retired.push(old) {
                        std::mem::forget(old);
                    }
                }
            }
            let (playing, restart) = shared.take_transport();
            engine.transport_running = playing;
            engine.watching = shared.watch.load(Ordering::Relaxed);
            if restart {
                engine.restart();
            }
            let gate = playing && shared.gate.load(Ordering::Relaxed);
            let recording = shared.capture.begin_buffer();
            let mut peak = 0.0f32;
            let listening = f32::from_bits(shared.volume.load(Ordering::Relaxed));
            for frame in data.chunks_mut(channels) {
                let stereo = engine.sample_stereo(playing, gate);
                if recording {
                    shared.capture.push(stereo);
                }
                let gain = volume.next(listening);
                let stereo = stereo.map(|s| s * gain);
                let sample = (stereo[0] + stereo[1]) * 0.5;
                peak = peak.max(stereo[0].abs()).max(stereo[1].abs());
                for (channel, out) in frame.iter_mut().enumerate() {
                    *out = T::from_sample(if channels == 1 {
                        sample
                    } else if channel < 2 {
                        stereo[channel]
                    } else {
                        0.0
                    });
                }
                scope_clock += 1;
                if scope_clock == 32 {
                    shared.scope[scope_index].store(sample.to_bits(), Ordering::Relaxed);
                    scope_index = (scope_index + 1) % 96;
                    scope_clock = 0;
                }
            }
            shared.level.store(peak.to_bits(), Ordering::Relaxed);
            if recording {
                shared.capture.end_buffer();
            }
            let (load, late) = meter.buffer(
                start.elapsed().as_secs_f32(),
                (data.len() / channels) as f32 / rate,
            );
            shared.load.store(load.to_bits(), Ordering::Relaxed);
            if late && playing {
                shared.dropouts.fetch_add(1, Ordering::Relaxed);
            }
        },
        move |_| {
            error.failed.store(true, Ordering::Relaxed);
            error.transport.store(0, Ordering::Relaxed);
        },
        None,
    )
}

struct State {
    smooth: Module,
    effect: Option<Box<crate::effects::Effect>>,
    modal: Option<Box<crate::resonator::Bank>>,
    shaper: Option<Box<Shaper>>,
    spectral: Option<Box<crate::response::Spectral>>,
    unit: Option<Box<crate::units::Unit>>,
    phase: f32,
    weights: [f32; 3],
    filter: [f32; 2],
    colored: crate::filters::Colored,
    join: crate::units::Join,
    additive: crate::drawn::Additive,
    /// What it plays has been replaced.
    rejoin: bool,
    delay: Vec<f32>,
    cursor: usize,
    noise: u32,
    envelope: f32,
    stage: u8,
    gate: bool,
    release_step: f32,
    held: f32,
    sequence: crate::sequence::Sequencer,
    media: crate::media::Playback,
    live: Option<Box<crate::live_media::Live>>,
    sampler: crate::sampler::Player,
    speech: crate::speech::Voice,
}
impl State {
    fn new(m: &Module, rate: f32, id: Id) -> Self {
        let mut weights = [0.0; 3];
        weights[m.wave as usize] = 1.0;
        Self {
            smooth: m.clone(),
            modal: (m.kind == Kind::Modal).then(|| Box::new(crate::resonator::Bank::new(m))),
            effect: crate::effects::Effect::new(m.kind, rate).map(Box::new),
            shaper: matches!(
                m.kind,
                Kind::Drive | Kind::Clip | Kind::Fold | Kind::Wrap | Kind::LineShape
            )
            .then(Default::default),
            unit: crate::units::Unit::new(m.kind, rate, crate::poly::seed(id)).map(Box::new),
            spectral: (m.kind == Kind::LineSpectrum).then(Default::default),
            phase: if matches!(m.kind, Kind::Random | Kind::Reduce) {
                1.0
            } else {
                0.0
            },
            weights,
            filter: [0.0; 2],
            join: Default::default(),
            additive: Default::default(),
            rejoin: false,
            colored: {
                let mut colored = crate::filters::Colored::default();
                colored.reset(m.model);
                colored
            },
            delay: match m.kind {
                Kind::Delay | Kind::Comb => vec![0.0; (rate * 4.0) as usize + 2],
                Kind::LineFilter => vec![0.0; 2 * crate::response::TAPS],
                _ => vec![],
            },
            cursor: 0,
            noise: crate::poly::seed(id)
                .wrapping_mul(747796405)
                .wrapping_add(1)
                .max(1),
            envelope: 0.0,
            stage: 0,
            gate: false,
            release_step: 0.0,
            held: if m.kind == Kind::Keyboard {
                m.note
            } else if m.kind == Kind::Wavetable {
                m.position.clamp(0.0, 1.0)
            } else {
                0.0
            },
            sequence: crate::sequence::Sequencer::seeded(crate::poly::seed(id).wrapping_add(1)),
            live: if crate::live_media::is_live(m.kind) {
                crate::live_media::Frame::from_module(m)
                    .map(|f| Box::new(crate::live_media::Live::new(&f)))
            } else {
                None
            },
            media: crate::media::Playback::default(),
            sampler: crate::sampler::Player::default(),
            speech: crate::speech::Voice::default(),
        }
    }
}

struct Voice {
    id: Id,
    target: Module,
    state: State,
    inputs: Vec<crate::graph::Edge>,
    mods: Vec<crate::graph::Edge>,
    monitor: Arc<Monitor>,
    monitor_tick: usize,
    table: Table,
    copy: Option<usize>,
    stereo: bool,
    /// The right side of a processor that is fed stereo; `state` is the left one then.
    right: Option<Box<State>>,
    /// Where a Player's notes come from, and its copies.
    notes: Option<(usize, std::ops::Range<usize>)>,
    /// Outputs with a cable, and their peaks since they were last published.
    peaks: Vec<(usize, f32)>,
}
pub struct Engine {
    frames: Vec<Option<Box<crate::live_media::Frame>>>,
    seeds: Vec<Option<Box<crate::live_media::Frame>>>,
    voices: Vec<Voice>,
    order: Vec<usize>,
    copies: Vec<crate::poly::CopyOf>,
    /// Which nodes are piano rolls.
    rolls: Vec<bool>,
    /// Has stereo boxes or poly voices.
    wide: bool,
    playing_copies: Vec<crate::poly::Playing>,
    /// Left and right of stereo boxes. Empty without any.
    sides: Vec<[f32; 2]>,
    previous_sides: Vec<[f32; 2]>,
    values: Vec<f32>,
    previous: Vec<f32>,
    auxiliary: Vec<[f32; OUTPUTS]>,
    previous_auxiliary: Vec<[f32; OUTPUTS]>,
    transport_running: bool,
    /// Measure the time each box takes, once every METER_EVERY samples.
    pub metering: bool,
    meter_tick: usize,
    /// Collect the peaks of outputs that have a cable.
    pub watching: bool,
    rate: f32,
    smoothing: f32,
    gain: f32,
    last: [f32; 2],
    transition: bool,
    offset: [f32; 2],
    dc_input: [f32; 2],
    dc_output: [f32; 2],
    dc_pole: f32,
    limiter: crate::limiter::Limiter,
}
impl Engine {
    pub fn new(graph: &Graph, rate: f32) -> Self {
        let voices = graph
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| Voice {
                id: n.id,
                monitor: Arc::new(Monitor {
                    media: if crate::live_media::is_live(n.module.kind) {
                        Some(ArrayQueue::new(2))
                    } else {
                        None
                    },
                    ..Monitor::default()
                }),
                monitor_tick: 0,
                table: Table::prepare(&n.module, rate),
                copy: n.copy,
                stereo: n.stereo,
                right: (n.stereo && crate::stereo::processes(n.module.kind))
                    .then(|| Box::new(State::new(&n.module, rate, n.id))),
                notes: n.notes.map(|(source, count)| {
                    let first = graph.copies.iter().position(|c| c.player == i).unwrap_or(0);
                    (source, first..first + count)
                }),
                peaks: {
                    let mut used: Vec<_> = graph
                        .edges
                        .iter()
                        .filter(|e| e.from == i)
                        .map(|e| (e.output as usize, 0.0))
                        .collect();
                    used.sort_by_key(|(port, _)| *port);
                    used.dedup_by_key(|(port, _)| *port);
                    used
                },
                target: n.module.clone(),
                state: State::new(&n.module, rate, n.id),
                inputs: graph
                    .edges
                    .iter()
                    .filter(|e| e.to == i && e.parameter.is_none())
                    .cloned()
                    .collect(),
                mods: graph
                    .edges
                    .iter()
                    .filter(|e| e.to == i && e.parameter.is_some())
                    .cloned()
                    .collect(),
            })
            .collect();
        Self {
            frames: graph
                .nodes
                .iter()
                .map(|n| crate::live_media::Frame::from_module(&n.module))
                .collect(),
            seeds: graph
                .nodes
                .iter()
                .map(|n| {
                    if crate::live_media::is_live(n.module.kind) {
                        crate::live_media::Frame::from_module(&n.module)
                    } else {
                        None
                    }
                })
                .collect(),
            voices,
            order: graph.order.clone(),
            wide: !graph.copies.is_empty() || graph.nodes.iter().any(|n| n.stereo),
            copies: graph.copies.clone(),
            rolls: graph
                .nodes
                .iter()
                .map(|n| n.module.kind == Kind::PianoRoll)
                .collect(),
            playing_copies: vec![Default::default(); graph.copies.len()],
            sides: crate::stereo::sides(graph),
            previous_sides: crate::stereo::sides(graph),
            values: vec![0.0; graph.nodes.len()],
            previous: vec![0.0; graph.nodes.len()],
            auxiliary: vec![[0.0; OUTPUTS]; graph.nodes.len()],
            previous_auxiliary: vec![[0.0; OUTPUTS]; graph.nodes.len()],
            transport_running: true,
            metering: false,
            meter_tick: 0,
            watching: false,
            rate,
            smoothing: 1.0 - (-1.0 / (rate * 0.015)).exp(),
            gain: 0.0,
            last: [0.0; 2],
            transition: false,
            offset: [0.0; 2],
            dc_input: [0.0; 2],
            dc_output: [0.0; 2],
            dc_pole: 1.0 - TAU * OUTPUT_DC_HZ / rate,
            limiter: crate::limiter::Limiter::new(rate),
        }
    }
    pub fn inherit(&mut self, old: &mut Self) {
        for (i, v) in self.voices.iter_mut().enumerate() {
            if let Some(j) = old
                .voices
                .iter()
                .position(|p| p.id == v.id && p.target.kind == v.target.kind)
            {
                // New source data needs freshly prepared live state. Swap it out
                // before inheriting other DSP state; destruction remains off-thread.
                if v.target.data != old.voices[j].target.data {
                    std::mem::swap(&mut v.state.live, &mut old.voices[j].state.live);
                } else if crate::live_media::is_live(v.target.kind) {
                    std::mem::swap(&mut self.frames[i], &mut old.frames[j]);
                }
                std::mem::swap(&mut v.state, &mut old.voices[j].state);
                let previous = &mut old.voices[j];
                if v.right.is_some() && previous.right.is_some() {
                    std::mem::swap(&mut v.right, &mut previous.right);
                }
                let replaced = v.target.data != previous.target.data
                    || v.target.waves != previous.target.waves
                    || v.target.drawn != previous.target.drawn;
                v.state.rejoin = replaced;
                if let Some(right) = &mut v.right {
                    right.rejoin = replaced;
                }
                if v.target.speech != old.voices[j].target.speech {
                    v.state.speech = crate::speech::Voice::default();
                }
                if v.target.data != old.voices[j].target.data {
                    v.state.media = crate::media::Playback::default();
                    v.state.sampler = crate::sampler::Player::default();
                }
                self.values[i] = old.values[j];
                self.auxiliary[i] = old.auxiliary[j];
                if let (Some(side), Some(old)) = (self.sides.get_mut(i), old.sides.get(j)) {
                    *side = *old;
                }
            }
        }
        for (copy, playing) in self.copies.iter().zip(&mut self.playing_copies) {
            let player = self.voices[copy.player].id;
            if let Some(j) = old
                .copies
                .iter()
                .position(|c| c.index == copy.index && old.voices[c.player].id == player)
            {
                std::mem::swap(playing, &mut old.playing_copies[j]);
            }
        }
        self.metering = old.metering;
        self.watching = old.watching;
        self.gain = old.gain;
        self.last = old.last;
        self.dc_input = old.dc_input;
        self.dc_output = old.dc_output;
        std::mem::swap(&mut self.limiter, &mut old.limiter);
        self.transition = true;
    }
    pub fn restart(&mut self) {
        // Clear runtime history in place; never allocate or free callback memory.
        // Restore every medium first so cross-medium loops cannot read stale seeds.
        for (frame, seed) in self.frames.iter_mut().zip(&self.seeds) {
            if let (Some(frame), Some(seed)) = (frame, seed) {
                frame.as_mut().clone_from(seed);
            }
        }
        for (i, voice) in self.voices.iter_mut().enumerate() {
            let m = &voice.target;
            for s in std::iter::once(&mut voice.state).chain(voice.right.as_deref_mut()) {
                for &param in m.kind.parameters() {
                    *param.value_mut(&mut s.smooth) = param.value(m);
                }
                s.smooth.wave = m.wave;
                s.phase = if matches!(m.kind, Kind::Random | Kind::Reduce) {
                    1.0
                } else {
                    0.0
                };
                s.weights = [0.0; 3];
                s.weights[m.wave as usize] = 1.0;
                s.filter = [0.0; 2];
                s.colored.reset(m.model);
                s.join = Default::default();
                s.additive = Default::default();
                s.rejoin = false;
                s.delay.fill(0.0);
                s.cursor = 0;
                s.noise = crate::poly::seed(voice.id)
                    .wrapping_mul(747796405)
                    .wrapping_add(1)
                    .max(1);
                s.envelope = 0.0;
                s.stage = 0;
                s.gate = false;
                s.release_step = 0.0;
                s.held = if m.kind == Kind::Keyboard {
                    m.note
                } else if m.kind == Kind::Wavetable {
                    m.position.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if let Some(bank) = &mut s.modal {
                    bank.reset(m);
                }
                if let Some(effect) = &mut s.effect {
                    effect.reset();
                }
                if let Some(shaper) = &mut s.shaper {
                    **shaper = Shaper::default();
                }
                if let Some(spectral) = &mut s.spectral {
                    spectral.reset();
                }
                if let Some(unit) = &mut s.unit {
                    unit.reset(crate::poly::seed(voice.id));
                }
                if let (Some(live), Some(seed)) = (&mut s.live, &self.seeds[i]) {
                    live.reset(seed);
                }
                s.sequence =
                    crate::sequence::Sequencer::seeded(crate::poly::seed(voice.id).wrapping_add(1));
                s.media = crate::media::Playback::default();
                s.sampler = crate::sampler::Player::default();
                s.speech = crate::speech::Voice::default();
            }
            voice.monitor_tick = 0;
            voice.monitor.keyboard.store(0, Ordering::Relaxed);
            voice.monitor.hold(std::iter::empty());
            voice.monitor.cursor.store(0, Ordering::Relaxed);
            for sample in &voice.monitor.samples {
                sample.store(0, Ordering::Relaxed);
            }
        }
        self.playing_copies.fill(Default::default());
        self.sides.fill([0.0; 2]);
        self.previous_sides.fill([0.0; 2]);
        self.values.fill(0.0);
        self.previous.fill(0.0);
        self.auxiliary.fill([0.0; OUTPUTS]);
        self.previous_auxiliary.fill([0.0; OUTPUTS]);
        self.gain = 0.0;
        self.last = [0.0; 2];
        self.offset = [0.0; 2];
        self.dc_input = [0.0; 2];
        self.dc_output = [0.0; 2];
        self.limiter.reset();
        self.transition = false;
    }
    pub fn sample(&mut self, playing: bool, gate: bool) -> f32 {
        let frame = self.sample_stereo(playing, gate);
        (frame[0] + frame[1]) * 0.5
    }
    /// A box's main output after the last sample.
    pub fn value(&self, id: Id) -> Option<f32> {
        self.voices
            .iter()
            .position(|v| v.id == id)
            .map(|i| self.values[i])
    }
    /// One of a box's outputs after the last sample.
    pub fn output(&self, id: Id, output: Output) -> Option<f32> {
        self.voices
            .iter()
            .position(|v| v.id == id)
            .map(|i| self.auxiliary[i][output as usize])
    }
    /// How many copies of poly voices sound.
    pub fn copies_awake(&self) -> usize {
        self.playing_copies.iter().filter(|c| !c.asleep).count()
    }
    pub fn monitor(&self, id: Id) -> Option<Arc<Monitor>> {
        self.voices
            .iter()
            .find(|v| v.id == id)
            .map(|v| v.monitor.clone())
    }
    /// The exact completed medium currently read by the signal outputs.
    pub fn media_frame(&self, id: Id) -> Option<&crate::live_media::Frame> {
        self.voices
            .iter()
            .position(|v| v.id == id)
            .and_then(|i| self.frames[i].as_deref())
    }
    pub fn sample_stereo(&mut self, playing: bool, gate: bool) -> [f32; 2] {
        if self.wide {
            self.run::<true>(playing, gate)
        } else {
            self.run::<false>(playing, gate)
        }
    }
    /// Without stereo boxes and poly voices, not even the questions about them are asked.
    fn run<const WIDE: bool>(&mut self, playing: bool, gate: bool) -> [f32; 2] {
        let mut output = [0.0; 2];
        self.previous.copy_from_slice(&self.values);
        self.previous_auxiliary.copy_from_slice(&self.auxiliary);
        if WIDE {
            self.previous_sides.copy_from_slice(&self.sides);
        }
        // A prime interval, so it can't stay in step with a pattern or block size.
        // One clock read per box on 1 of 101 samples; no system call on macOS.
        self.meter_tick = (self.meter_tick + 1) % METER_EVERY;
        let mut mark = (self.metering && self.meter_tick == 0).then(std::time::Instant::now);
        for &i in &self.order {
            let copy = if WIDE { self.voices[i].copy } else { None };
            if WIDE && copy.is_some_and(|c| self.playing_copies[c].asleep) {
                continue;
            }
            // What a Player hears: its source's outputs and the keys held there.
            let source = if WIDE {
                self.voices[i]
                    .notes
                    .as_ref()
                    .map(|(from, _)| (self.auxiliary[*from], self.voices[*from].monitor.clone()))
            } else {
                None
            };
            let channels = if WIDE {
                1 + self.voices[i].right.is_some() as usize
            } else {
                1
            };
            for channel in 0..channels {
                let signal = |edge: &crate::graph::Edge| {
                    let raw = if WIDE && edge.stereo {
                        if edge.feedback {
                            self.previous_sides[edge.from][channel]
                        } else {
                            self.sides[edge.from][channel]
                        }
                    } else if edge.output == Output::Main {
                        if edge.feedback {
                            self.previous[edge.from]
                        } else {
                            self.values[edge.from]
                        }
                    } else if edge.feedback {
                        self.previous_auxiliary[edge.from][edge.output as usize]
                    } else {
                        self.auxiliary[edge.from][edge.output as usize]
                    };
                    if matches!(
                        edge.conversion,
                        crate::media::Conversion::Speech | crate::media::Conversion::Media
                    ) {
                        0.0
                    } else {
                        let value = edge.conversion.apply(raw) * edge.gain + edge.offset;
                        match edge.copy {
                            Some(copy) if WIDE => value * self.playing_copies[copy].gain,
                            _ => value,
                        }
                    }
                };
                let v = &mut self.voices[i];
                let input: f32 = v.inputs.iter().map(&signal).sum();
                let s = match &mut v.right {
                    Some(right) if WIDE && channel == 1 => right,
                    _ => &mut v.state,
                };
                let k = self.smoothing;
                if WIDE && copy.is_some_and(|c| self.playing_copies[c].woken) {
                    for &param in v.target.kind.parameters() {
                        *param.value_mut(&mut s.smooth) = param.value(&v.target);
                    }
                }
                macro_rules! smooth { ($($p:ident),*) => { $(s.smooth.$p += k * (v.target.$p - s.smooth.$p);)* }; }
                smooth!(
                    frame_rate,
                    shift_x,
                    shift_y,
                    rotate,
                    brightness,
                    material,
                    contrast,
                    char_shift,
                    scroll,
                    scramble,
                    depth,
                    frequency,
                    amplitude,
                    cutoff,
                    resonance,
                    time,
                    feedback,
                    mix,
                    attack,
                    decay,
                    sustain,
                    release,
                    drive,
                    threshold,
                    bits,
                    value,
                    gate,
                    width,
                    ratio,
                    swing,
                    operand,
                    select,
                    root,
                    input_c,
                    input_d,
                    level_a,
                    level_b,
                    level_c,
                    level_d,
                    speed,
                    y,
                    formant,
                    voicing,
                    breathiness,
                    pan,
                    semitones,
                    left_input,
                    right_input,
                    end_position,
                    grain_size,
                    density,
                    spread
                );
                // Base edits are smoothed. External signals are applied every sample,
                // independently per parameter, with no source classification or CV remapping.
                let mut m = s.smooth.clone();
                m.modes = v.target.modes;
                m.pattern = v.target.pattern.clone();
                m.step_rows = v.target.step_rows.clone();
                m.roll = v.target.roll.clone();
                m.note = v.target.note;
                m.velocity = v.target.velocity;
                m.looping = v.target.looping;
                m.phoneme = v.target.phoneme;
                m.trigger = v.target.trigger;
                m.freeze = v.target.freeze;
                // Event and address inputs must not slew across thresholds or integer positions.
                m.clock = v.target.clock;
                m.reset = v.target.reset;
                m.position = v.target.position;
                m.direction = v.target.direction;
                m.length = v.target.length;
                for edge in &v.mods {
                    if edge.mapping == crate::model::Mapping::Replace {
                        *edge.parameter.unwrap().value_mut(&mut m) = 0.0;
                    }
                }
                let mut octave_frequency = 0.0f32;
                let mut octave_cutoff = 0.0f32;
                for edge in &v.mods {
                    let parameter = edge.parameter.unwrap();
                    let value = signal(edge);
                    if edge.mapping == crate::model::Mapping::Octaves {
                        match parameter {
                            crate::parser::Param::Frequency => octave_frequency += value,
                            crate::parser::Param::Cutoff => octave_cutoff += value,
                            _ => {}
                        }
                    } else {
                        *parameter.value_mut(&mut m) += value;
                    }
                }
                m.frequency *= 2.0f32.powf(octave_frequency.clamp(-32.0, 32.0));
                m.cutoff *= 2.0f32.powf(octave_cutoff.clamp(-32.0, 32.0));
                m.resonance = m.resonance.clamp(0.1, 100.0);
                if m.kind == Kind::Clip {
                    m.threshold = m.threshold.abs().max(0.0001);
                }
                m.bits = m.bits.clamp(1.0, 24.0);
                m.mix = m.mix.clamp(0.0, 1.0);
                m.sustain = m.sustain.clamp(0.0, 1.0);
                m.attack = m.attack.max(1.0 / self.rate);
                m.decay = m.decay.max(1.0 / self.rate);
                m.release = m.release.max(1.0 / self.rate);
                m.time = m.time.clamp(1.0 / self.rate, m.longest_time());
                let patched_gate = v
                    .mods
                    .iter()
                    .any(|e| e.parameter == Some(crate::parser::Param::Gate));
                let gate = if patched_gate {
                    m.gate >= 0.5
                } else {
                    gate || m.gate >= 0.5
                };

                let mut ports = [0.0; OUTPUTS];
                // Of a source with two sides.
                let mut sides = [0.0; 2];
                let value = match v.target.kind {
                    Kind::Modal => s
                        .modal
                        .as_mut()
                        .expect("resonator prepared with voice")
                        .process(input, &m, self.rate),
                    Kind::Phaser | Kind::Flanger | Kind::Chorus | Kind::Reverb => s
                        .effect
                        .as_mut()
                        .expect("effect prepared with voice")
                        .process(input, &m, self.rate),
                    Kind::Keyboard => {
                        let packed = v.monitor.keyboard.load(Ordering::Relaxed);
                        let pressed = packed & 255 != 0;
                        let note = if pressed {
                            ((packed & 255) - 1) as f32
                        } else {
                            m.note.clamp(0.0, 127.0)
                        };
                        let high = playing && (pressed || m.gate >= 0.5);
                        let changed = s.held != note;
                        if high {
                            s.held = note;
                        }
                        ports[Output::Gate as usize] = high as u8 as f32;
                        ports[Output::Trigger as usize] =
                            (high && (!s.gate || changed)) as u8 as f32;
                        ports[Output::Velocity as usize] = if high {
                            if pressed {
                                ((packed >> 8) & 127) as f32 / 127.0
                            } else {
                                m.velocity.clamp(0.0, 1.0)
                            }
                        } else {
                            0.0
                        };
                        ports[Output::Raw as usize] = s.held;
                        s.gate = high;
                        crate::sequence::hz(s.held)
                    }
                    Kind::Pan => {
                        let stereo = crate::instruments::pan(input * m.amplitude, m.pan);
                        ports[Output::Left as usize] = stereo[0];
                        ports[Output::Right as usize] = stereo[1];
                        sides = stereo;
                        (stereo[0] + stereo[1]) * 0.5
                    }
                    Kind::Transpose => input * 2.0f32.powf(m.semitones.clamp(-96.0, 96.0) / 12.0),
                    Kind::Compressor => {
                        let peak = input.abs();
                        let time = if peak > s.envelope {
                            m.attack
                        } else {
                            m.release
                        };
                        s.envelope +=
                            (1.0 - (-1.0 / (self.rate * time)).exp()) * (peak - s.envelope);
                        let threshold = m.threshold.clamp(0.001, 1.0);
                        let gain = if s.envelope > threshold {
                            (s.envelope / threshold).powf(1.0 / m.ratio.clamp(1.0, 64.0) - 1.0)
                        } else {
                            1.0
                        };
                        ports[Output::Envelope as usize] = gain;
                        input * gain * m.amplitude
                    }
                    Kind::Out => {
                        let mut frame = [m.left_input, m.right_input];
                        for edge in &v.inputs {
                            if WIDE && edge.stereo {
                                let sides = if edge.feedback {
                                    &self.previous_sides[edge.from]
                                } else {
                                    &self.sides[edge.from]
                                };
                                let fade = edge.copy.map_or(1.0, |c| self.playing_copies[c].gain);
                                frame[0] += (sides[0] * edge.gain + edge.offset) * fade;
                                frame[1] += (sides[1] * edge.gain + edge.offset) * fade;
                            } else {
                                let mono = signal(edge);
                                frame[0] += mono;
                                frame[1] += mono;
                            }
                        }
                        output[0] += frame[0] * m.amplitude;
                        output[1] += frame[1] * m.amplitude;
                        (frame[0] + frame[1]) * 0.5 * m.amplitude
                    }
                    Kind::Sampler | Kind::Granular => {
                        if let Some(data) = &v.target.data {
                            let triggered =
                                v.mods.iter().any(|e| e.parameter == Some(Param::Trigger));
                            let mut side = 0.0;
                            if let Some(data) = data.side.as_ref().filter(|_| WIDE && v.stereo) {
                                // The same reading of the other half of the file.
                                let mut player = s.sampler.clone();
                                side = player.process(data, &m, self.rate, playing, triggered)[0];
                            }
                            ports = s.sampler.process(data, &m, self.rate, playing, triggered);
                            sides = [ports[0] + side, ports[0] - side];
                            ports[0]
                        } else {
                            0.0
                        }
                    }
                    Kind::Picture | Kind::TextFx => {
                        let live = s.live.as_mut().expect("prepared live state");
                        let current = self.frames[i].as_deref().expect("prepared frame");
                        let seed = self.seeds[i].as_deref().expect("prepared seed");
                        let incoming = v
                            .inputs
                            .iter()
                            .find(|e| e.conversion == crate::media::Conversion::Media)
                            .and_then(|e| self.frames[e.from].as_deref())
                            .unwrap_or(seed);
                        let changed = live.process(current, incoming, seed, &m, self.rate, playing);
                        if changed {
                            std::mem::swap(self.frames[i].as_mut().unwrap(), &mut live.work);
                        }
                        let frame = self.frames[i].as_deref().unwrap();
                        if changed || v.monitor_tick == 0 {
                            if let Some(queue) = &v.monitor.media {
                                if queue.is_full() {
                                    queue.pop();
                                }
                                let _ = queue.push(frame.clone());
                            }
                        }
                        ports = frame.values(
                            live.position(
                                &m,
                                v.mods.iter().any(|e| e.parameter == Some(Param::Position)),
                            ),
                            m.y,
                            m.amplitude,
                        );
                        ports[0]
                    }
                    Kind::AudioFile | Kind::ImageFile | Kind::TextFile | Kind::ByteFile => {
                        if let Some(data) = &v.target.data {
                            let address =
                                v.mods.iter().any(|e| e.parameter == Some(Param::Position));
                            let triggered =
                                v.mods.iter().any(|e| e.parameter == Some(Param::Trigger));
                            let mut side = 0.0;
                            if let Some(data) = data.side.as_ref().filter(|_| WIDE && v.stereo) {
                                let mut playback = s.media.clone();
                                side = playback
                                    .process(data, &m, self.rate, playing, address, triggered)[0];
                            }
                            ports = s
                                .media
                                .process(data, &m, self.rate, playing, address, triggered);
                            sides = [ports[0] + side, ports[0] - side];
                            ports[0]
                        } else {
                            0.0
                        }
                    }
                    Kind::Tts => {
                        if v.target.speech.is_empty() && !v.inputs.is_empty() {
                            m.phoneme += input;
                        }
                        let pcm = v.target.speech_pcm.as_deref();
                        let numeric = v.mods.iter().any(|e| e.parameter == Some(Param::Phoneme))
                            || v.inputs
                                .iter()
                                .any(|e| e.conversion != crate::media::Conversion::Speech);
                        let value = if v.target.speech.is_empty() && !numeric {
                            0.0
                        } else {
                            s.speech.process(
                                &m,
                                pcm,
                                self.rate,
                                playing,
                                v.mods.iter().any(|e| e.parameter == Some(Param::Trigger)),
                            )
                        };
                        if let Some(data) = pcm {
                            ports[Output::Phase as usize] =
                                (s.speech.position / data.len().max(1) as f64) as f32;
                        }
                        value
                    }
                    Kind::Convert => {
                        let interpretation =
                            crate::media::Conversion::ALL[(m.select.round() as usize).min(4)];
                        interpretation.apply(input) * m.amplitude
                    }

                    Kind::Osc | Kind::Lfo => {
                        let freq = m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45);
                        let dt = freq / self.rate;
                        let p = s.phase;
                        let waves = [
                            (p * TAU).sin(),
                            2.0 * p - 1.0 - poly_blep(p, dt.abs()),
                            (if p < 0.5 { 1.0 } else { -1.0 }) + poly_blep(p, dt.abs())
                                - poly_blep((p + 0.5) % 1.0, dt.abs()),
                        ];
                        let mut x = 0.0;
                        for (w, &sample) in waves.iter().enumerate() {
                            s.weights[w] +=
                                k * ((v.target.wave as usize == w) as u8 as f32 - s.weights[w]);
                            x += sample * s.weights[w];
                        }
                        s.phase = (p + dt).rem_euclid(1.0);
                        x * m.amplitude
                    }
                    Kind::Kick
                    | Kind::Snare
                    | Kind::Hat
                    | Kind::Synth
                    | Kind::ColorNoise
                    | Kind::Dust
                    | Kind::Crackle
                    | Kind::Logistic
                    | Kind::Lorenz
                    | Kind::Gendy
                    | Kind::Struck
                    | Kind::Plucked
                    | Kind::Bowed
                    | Kind::Blown => {
                        m.gate = gate as u8 as f32;
                        m.wave = v.target.wave;
                        s.unit
                            .as_mut()
                            .expect("unit prepared with voice")
                            .process(input, &m, self.rate, &mut ports)
                    }
                    Kind::Wavetable => {
                        let dt = m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45) / self.rate;
                        // Half a millisecond takes the edge off a jump and lets audio through.
                        let position = finite(m.position).clamp(0.0, 1.0);
                        s.held += (position - s.held) * (1.0 - (-1.0 / (0.0005 * self.rate)).exp());
                        let x = match &v.table {
                            Table::Waves(waves) => {
                                let at = s.held * (waves.len() - 1) as f32;
                                let i = (at as usize).min(waves.len() - 1);
                                let next = (i + 1).min(waves.len() - 1);
                                let a = waves[i].read(s.phase, dt);
                                let b = waves[next].read(s.phase, dt);
                                a + (b - a) * (at - i as f32)
                            }
                            _ => 0.0,
                        };
                        s.phase = (s.phase + dt).rem_euclid(1.0);
                        let x = s.join.process(x, s.rejoin, self.rate);
                        s.rejoin = false;
                        x * m.amplitude
                    }
                    Kind::Voices => {
                        if let (
                            Some(crate::units::Unit::Voices(player)),
                            Some((from, range)),
                            Some((heard_ports, source)),
                        ) = (s.unit.as_deref_mut(), &v.notes, &source)
                        {
                            let heard = crate::poly::Heard {
                                keys: if playing { source.keys() } else { [0; 2] },
                                velocity: &|note| source.velocity(note),
                                ports: heard_ports,
                                roll: self.rolls[*from],
                            };
                            player.process(
                                &heard,
                                &mut self.playing_copies[range.clone()],
                                self.rate,
                                &mut ports,
                            );
                        }
                        0.0
                    }
                    Kind::LinePartials => {
                        let dt = m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45) / self.rate;
                        match &v.table {
                            Table::Partials(drawn) => {
                                s.additive.process(drawn, dt, self.rate) * m.amplitude
                            }
                            _ => 0.0,
                        }
                    }
                    Kind::LineWave => {
                        let dt = m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45) / self.rate;
                        let value = match &v.table {
                            Table::Cycle(cycle) => cycle.read(s.phase, dt),
                            _ => 0.0,
                        };
                        s.phase = (s.phase + dt).rem_euclid(1.0);
                        value * m.amplitude
                    }
                    Kind::LineMotion => {
                        let triggered = v.mods.iter().any(|e| e.parameter == Some(Param::Trigger));
                        let high = m.trigger >= 0.5;
                        let mut restarted = false;
                        if triggered && high && !s.gate {
                            s.phase = 0.0;
                            s.stage = 1;
                            restarted = true;
                        } else if !triggered && s.stage == 0 && playing {
                            s.stage = 1;
                            restarted = true;
                        }
                        s.gate = high;
                        let shape: &[f32] = match &v.table {
                            Table::Time(shape) => shape,
                            _ => &[0.0],
                        };
                        if s.stage != 0 {
                            let value = drawn::read(shape, s.phase);
                            // A jump, at a retrigger or a loop whose ends differ, fades over
                            // a few milliseconds instead of clicking.
                            s.envelope = if restarted || s.stage == 3 {
                                s.held - value
                            } else {
                                s.envelope * (-1.0 / (0.002 * self.rate)).exp()
                            };
                            s.held = value + s.envelope;
                            if s.stage == 3 {
                                s.stage = 1;
                            }
                        }
                        ports[Output::Phase as usize] = s.phase;
                        if s.stage == 1 && playing {
                            s.phase += 1.0 / (m.time * self.rate);
                            if s.phase >= 1.0 {
                                ports[Output::End as usize] = 1.0;
                                if m.looping >= 0.5 {
                                    s.phase -= 1.0;
                                    s.stage = 3;
                                } else {
                                    s.phase = 1.0;
                                    s.stage = 2;
                                }
                            }
                        }
                        s.held * m.amplitude
                    }
                    Kind::LineFilter => {
                        let wet = match &v.table {
                            Table::Filter(taps) => crate::response::convolve(
                                taps,
                                &mut s.delay,
                                &mut s.cursor,
                                finite(input),
                            ),
                            _ => input,
                        };
                        (input * (1.0 - m.mix) + wet * m.mix) * m.amplitude
                    }
                    Kind::LineShape => match &v.table {
                        Table::Transfer(curve) => {
                            shaper(&mut s.shaper).process(input * m.drive, Curve::Drawn(curve))
                                * m.amplitude
                        }
                        _ => input * m.amplitude,
                    },
                    Kind::LineSpectrum => {
                        let wet = match (&v.table, &mut s.spectral) {
                            (Table::Spectrum(gains), Some(spectral)) => {
                                spectral.process(input, gains)
                            }
                            _ => input,
                        };
                        (input * (1.0 - m.mix) + wet * m.mix) * m.amplitude
                    }
                    Kind::Noise => {
                        s.noise ^= s.noise << 13;
                        s.noise ^= s.noise >> 17;
                        s.noise ^= s.noise << 5;
                        (s.noise as f32 / u32::MAX as f32 * 2.0 - 1.0) * m.amplitude
                    }
                    Kind::Vca => input * m.amplitude,
                    Kind::Lpf | Kind::Hpf | Kind::Bpf | Kind::Notch => {
                        // Topology-preserving state-variable filter; bounded Q and cutoff.
                        let changed = s.colored.choose(v.target.model, input, m.resonance);
                        if changed {
                            s.filter = [0.0, finite(input)];
                        }
                        let x = if v.target.model != crate::filters::Model::Clean {
                            s.colored.process(
                                input,
                                v.target.kind,
                                m.cutoff,
                                m.resonance,
                                self.rate,
                            )
                        } else {
                            let cutoff = m.cutoff.clamp(0.0, self.rate * 0.45);
                            let g = (PI * cutoff / self.rate).tan();
                            let damping = 1.0 / m.resonance;
                            let a1 = 1.0 / (1.0 + g * (g + damping));
                            let v1 = a1 * (s.filter[0] + g * (input - s.filter[1]));
                            let v2 = s.filter[1] + g * v1;
                            s.filter[0] = finite(2.0 * v1 - s.filter[0]);
                            s.filter[1] = finite(2.0 * v2 - s.filter[1]);
                            match v.target.kind {
                                Kind::Lpf => v2,
                                Kind::Bpf => damping * v1,
                                Kind::Notch => input - damping * v1,
                                _ => input - damping * v1 - v2,
                            }
                        };
                        s.colored.join(x, changed, self.rate)
                    }
                    Kind::Delay | Kind::Comb => {
                        let time = m.time;
                        let len = s.delay.len();
                        let read = (s.cursor as f32 - time * self.rate).rem_euclid(len as f32);
                        let a = (read as usize) % len;
                        let fraction = read.fract();
                        let delayed =
                            s.delay[a] * (1.0 - fraction) + s.delay[(a + 1) % len] * fraction;
                        let feedback_signal = if m.kind == Kind::Comb {
                            let coefficient = 1.0
                                - (-TAU * m.cutoff.clamp(0.0, self.rate * 0.45) / self.rate).exp();
                            s.held = finite(s.held + coefficient * (delayed - s.held));
                            s.held
                        } else {
                            delayed
                        };
                        s.delay[s.cursor] = finite(input + feedback_signal * m.feedback);
                        s.cursor = (s.cursor + 1) % len;
                        input * (1.0 - m.mix) + delayed * m.mix
                    }
                    Kind::Adsr => {
                        if gate && !s.gate {
                            s.stage = 1;
                        }
                        if !gate && s.gate {
                            s.stage = 4;
                            s.release_step = s.envelope;
                        }
                        s.gate = gate;
                        match s.stage {
                            1 => {
                                s.envelope += 1.0 / (m.attack * self.rate);
                                if s.envelope >= 1.0 {
                                    s.envelope = 1.0;
                                    s.stage = 2;
                                }
                            }
                            2 => {
                                s.envelope -= (1.0 - m.sustain) / (m.decay * self.rate);
                                if s.envelope <= m.sustain {
                                    s.envelope = m.sustain;
                                    s.stage = 3;
                                }
                            }
                            3 => s.envelope = m.sustain,
                            4 => {
                                s.envelope = (s.envelope
                                    - s.release_step / (m.release * self.rate))
                                    .max(0.0);
                                if s.envelope <= 0.0 {
                                    s.stage = 0;
                                }
                            }
                            _ => s.envelope = 0.0,
                        }
                        s.envelope * m.amplitude
                    }
                    Kind::Drive => {
                        shaper(&mut s.shaper).process(input * m.drive, Curve::Tanh) * m.amplitude
                    }
                    Kind::Clip => {
                        shaper(&mut s.shaper).process(input, Curve::Clip(m.threshold)) * m.amplitude
                    }
                    Kind::Fold => {
                        shaper(&mut s.shaper).process(input * m.drive, Curve::Fold) * m.amplitude
                    }
                    Kind::Rectify => input.abs() * m.amplitude,
                    Kind::Invert => -input * m.amplitude,
                    Kind::Gain => input * m.amplitude,
                    Kind::Mix => {
                        (input * m.level_a
                            + m.operand * m.level_b
                            + m.input_c * m.level_c
                            + m.input_d * m.level_d)
                            * m.amplitude
                    }
                    Kind::Crossfade => (input * (1.0 - m.mix) + m.operand * m.mix) * m.amplitude,
                    Kind::Offset => input * m.amplitude + m.value,
                    Kind::Minimum => input.min(m.operand),
                    Kind::Maximum => input.max(m.operand),
                    Kind::Wrap => {
                        shaper(&mut s.shaper).process(input * m.drive, Curve::Wrap) * m.amplitude
                    }
                    Kind::Tremolo => {
                        let modulation = 0.5 + 0.5 * (s.phase * TAU).sin();
                        s.phase = (s.phase
                            + m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45) / self.rate)
                            .rem_euclid(1.0);
                        input * (1.0 - m.mix + m.mix * modulation) * m.amplitude
                    }
                    Kind::DcBlock => {
                        // Normalized one-pole DC blocker; unity gain at Nyquist.
                        let pole = (-TAU * m.cutoff.clamp(1.0, self.rate * 0.45) / self.rate).exp();
                        let output =
                            finite((1.0 + pole) * 0.5 * (input - s.filter[0]) + pole * s.filter[1]);
                        s.filter = [finite(input), output];
                        output
                    }
                    Kind::NoiseGate => {
                        let coefficient = 1.0 - (-1.0 / (m.release * self.rate)).exp();
                        // Peak hold with exponential release avoids closing at each zero crossing.
                        s.envelope = input.abs().max(s.envelope * (1.0 - coefficient));
                        let target = if s.envelope >= m.threshold { 1.0 } else { 0.0 };
                        let time = if target > s.held { m.attack } else { m.release };
                        let smoothing = 1.0 - (-1.0 / (time * self.rate)).exp();
                        s.held = finite(s.held + smoothing * (target - s.held));
                        input * s.held * m.amplitude
                    }
                    Kind::Apf => {
                        // First-order all-pass: H(z) = (a + z^-1) / (1 + a z^-1).
                        let g = (PI * m.cutoff.clamp(1.0, self.rate * 0.45) / self.rate).tan();
                        let a = (g - 1.0) / (g + 1.0);
                        let y = finite(a * input + s.filter[0] - a * s.filter[1]);
                        s.filter = [finite(input), y];
                        y
                    }
                    Kind::Lpg => {
                        // Vactrol-inspired response: a continuous opening controls both
                        // gain and two low-pass poles; Release sets its ringing tail.
                        let opening = m.gate.clamp(0.0, 1.0);
                        let time = if opening > s.envelope {
                            m.attack
                        } else {
                            m.release
                        };
                        let follow = 1.0 - (-1.0 / (time * self.rate)).exp();
                        s.envelope = finite(s.envelope + follow * (opening - s.envelope));
                        let cutoff =
                            (m.cutoff * s.envelope * s.envelope).clamp(0.0, self.rate * 0.45);
                        let coefficient = 1.0 - (-TAU * cutoff / self.rate).exp();
                        s.filter[0] = finite(s.filter[0] + coefficient * (input - s.filter[0]));
                        s.filter[1] =
                            finite(s.filter[1] + coefficient * (s.filter[0] - s.filter[1]));
                        s.filter[1] * s.envelope * m.amplitude
                    }
                    Kind::Follower => {
                        let target = input.abs();
                        let time = if target > s.envelope {
                            m.attack
                        } else {
                            m.release
                        };
                        let coefficient = 1.0 - (-1.0 / (time * self.rate)).exp();
                        s.envelope = finite(s.envelope + coefficient * (target - s.envelope));
                        s.envelope * m.amplitude
                    }
                    Kind::Reduce | Kind::Random => {
                        if s.phase >= 1.0 {
                            s.phase = s.phase.fract();
                            s.held = if m.kind == Kind::Random {
                                s.noise ^= s.noise << 13;
                                s.noise ^= s.noise >> 17;
                                s.noise ^= s.noise << 5;
                                s.noise as f32 / u32::MAX as f32 * 2.0 - 1.0
                            } else {
                                input
                            };
                        }
                        s.phase += m.frequency.abs().min(self.rate) / self.rate;
                        s.held * m.amplitude
                    }
                    Kind::Dc => m.value,
                    Kind::Slew => {
                        let coefficient = 1.0 - (-1.0 / (m.time * self.rate)).exp();
                        s.held = finite(s.held + coefficient * (input - s.held));
                        s.held
                    }
                    Kind::Crush => {
                        let steps = 2.0f32.powf(m.bits - 1.0);
                        (input.clamp(-1.0, 1.0) * steps).round() / steps * m.amplitude
                    }
                    Kind::Ring => {
                        let freq = m.frequency.clamp(-self.rate * 0.45, self.rate * 0.45);
                        let output = input * (s.phase * TAU).sin() * m.amplitude;
                        s.phase = (s.phase + freq / self.rate).rem_euclid(1.0);
                        output
                    }
                    Kind::Clock
                    | Kind::Steps
                    | Kind::PianoRoll
                    | Kind::Curve
                    | Kind::Divider
                    | Kind::Multiplier
                    | Kind::Swing
                    | Kind::GateLength => {
                        let external = if matches!(m.kind, Kind::Steps | Kind::PianoRoll) {
                            v.mods
                                .iter()
                                .any(|e| e.parameter == Some(Param::ClockInput))
                        } else {
                            !v.inputs.is_empty()
                        };
                        let position = v.mods.iter().any(|e| e.parameter == Some(Param::Position));
                        ports = s.sequence.process(
                            &m,
                            self.rate,
                            input,
                            external,
                            position,
                            self.transport_running,
                        );
                        ports[0]
                    }
                    Kind::Quantizer => crate::sequence::quantize(input, &m),
                    Kind::Multiply => input * m.operand,
                    Kind::Compare => (input >= m.threshold) as u8 as f32,
                    Kind::Switch => {
                        if m.select >= 0.5 {
                            m.operand
                        } else {
                            input
                        }
                    }
                    Kind::Scope => input,
                    Kind::Hold => {
                        if patched_gate {
                            if gate && !s.gate {
                                s.held = input;
                            }
                            s.gate = gate;
                        } else {
                            s.phase += m.frequency.abs().min(self.rate * 0.45) / self.rate;
                            if s.phase >= 1.0 {
                                s.phase %= 1.0;
                                s.held = input;
                            }
                        }
                        s.held * m.amplitude
                    }
                };
                if channel == 0 {
                    self.values[i] = finite(value);
                    ports[0] = self.values[i];
                    self.auxiliary[i] = ports.map(finite);
                    if WIDE && v.stereo {
                        self.sides[i] = sides.map(finite);
                    }
                    if v.monitor_tick.wrapping_add(1).is_multiple_of(64) {
                        for &param in m.kind.parameters() {
                            v.monitor.parameters[param as usize]
                                .store(param.value(&m).to_bits(), Ordering::Relaxed);
                        }
                    }
                }
                if WIDE && channels == 2 {
                    // The box itself shows, and gives to mono cables, the mean.
                    self.sides[i][channel] = finite(value);
                    let [left, right] = self.sides[i];
                    if channel == 1 {
                        self.values[i] = (left + right) * 0.5;
                        self.auxiliary[i][0] = self.values[i];
                    }
                }
            }
            let v = &mut self.voices[i];
            v.monitor_tick = v.monitor_tick.wrapping_add(1);
            if self.watching {
                for (port, peak) in &mut v.peaks {
                    *peak = peak.max(self.auxiliary[i][*port].abs());
                    if v.monitor_tick.is_multiple_of(64) {
                        // Bits of positive floats sort like the floats.
                        v.monitor.peaks[*port].fetch_max(peak.to_bits(), Ordering::Relaxed);
                        *peak = 0.0;
                    }
                }
            }
            if v.monitor_tick.is_multiple_of(64) {
                for (dest, value) in v.monitor.values.iter().zip(self.auxiliary[i]) {
                    dest.store(value.to_bits(), Ordering::Relaxed);
                }
            }
            if v.monitor_tick
                .is_multiple_of(v.monitor.stride.load(Ordering::Relaxed).max(1))
            {
                let cursor = v.monitor.cursor.load(Ordering::Relaxed) % TRACE;
                let port = v.monitor.output.load(Ordering::Relaxed).min(OUTPUTS - 1);
                v.monitor.samples[cursor]
                    .store(self.auxiliary[i][port].to_bits(), Ordering::Relaxed);
                v.monitor
                    .cursor
                    .store((cursor + 1) % TRACE, Ordering::Release);
            }
            if let Some(mark) = &mut mark {
                let now = std::time::Instant::now();
                let cost = v.monitor.cost();
                // A sample interrupted by the system says nothing about the box.
                let took = (now.duration_since(*mark).as_nanos() as f32).min(cost * 8.0 + 500.0);
                v.monitor
                    .cost
                    .store((cost + 0.01 * (took - cost)).to_bits(), Ordering::Relaxed);
                *mark = now;
            }
        }
        if WIDE {
            for (copy, playing) in self.copies.iter().zip(&mut self.playing_copies) {
                if playing.asleep {
                    continue;
                }
                let level = copy.outs.iter().fold(0.0f32, |level, (node, port)| {
                    let sides = self.sides.get(*node).copied().unwrap_or_default();
                    level
                        .max(self.auxiliary[*node][*port as usize].abs())
                        .max(sides[0].abs())
                        .max(sides[1].abs())
                });
                if playing.rest(level, copy.hold, self.rate) {
                    for &node in &copy.nodes {
                        self.voices[node].monitor.cost.store(0, Ordering::Relaxed);
                        self.values[node] = 0.0;
                        self.auxiliary[node] = [0.0; OUTPUTS];
                        if let Some(sides) = self.sides.get_mut(node) {
                            *sides = [0.0; 2];
                        }
                    }
                }
            }
        }
        self.gain += self.smoothing * ((if playing { 1.0 } else { 0.0 }) - self.gain);
        if playing && self.gain > 0.9998 {
            self.gain = 1.0;
        }
        // Each speaker retains independent DC removal and transition smoothing.
        let mut frame = [0.0; 2];
        for channel in 0..2 {
            let value = finite(output[channel]);
            let dc =
                finite(value - self.dc_input[channel] + self.dc_pole * self.dc_output[channel]);
            self.dc_input[channel] = value;
            self.dc_output[channel] = dc;
            let raw = dc * self.gain;
            if self.transition {
                self.offset[channel] = self.last[channel] - raw;
            }
            frame[channel] = finite(raw + self.offset[channel]);
            self.offset[channel] *= 1.0 - self.smoothing;
        }
        self.transition = false;
        self.last = frame;
        self.limiter.process(frame)
    }
}

fn shaper(prepared: &mut Option<Box<Shaper>>) -> &mut Shaper {
    prepared.as_mut().expect("shaper prepared with voice")
}

// Only numerical failures are reset; normal patch levels and feedback are not limited.
fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let t = t / dt;
        t + t - t * t - 1.0
    } else if t > 1.0 - dt {
        let t = (t - 1.0) / dt;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// Offline rendering exercises the exact same DSP used by the native callback.
pub fn render_wav(path: &std::path::Path, graph: &Graph, seconds: f32) -> std::io::Result<()> {
    use std::io::Write;
    let rate = 48000u32;
    let frames = (seconds.clamp(0.1, 60.0) * rate as f32) as u32;
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    file.write_all(b"RIFF")?;
    file.write_all(&(36 + frames * 4).to_le_bytes())?;
    file.write_all(b"WAVEfmt ")?;
    file.write_all(&16u32.to_le_bytes())?;
    file.write_all(&1u16.to_le_bytes())?;
    file.write_all(&2u16.to_le_bytes())?;
    file.write_all(&rate.to_le_bytes())?;
    file.write_all(&(rate * 4).to_le_bytes())?;
    file.write_all(&4u16.to_le_bytes())?;
    file.write_all(&16u16.to_le_bytes())?;
    file.write_all(b"data")?;
    file.write_all(&(frames * 4).to_le_bytes())?;
    let mut prepared = graph.clone();
    prepared.prepare_speech().map_err(std::io::Error::other)?;
    let mut engine = Engine::new(&prepared, rate as f32);
    for i in 0..frames {
        let frame = engine.sample_stereo(i < frames.saturating_sub(2400), i < frames * 3 / 4);
        for sample in frame {
            file.write_all(&((sample * i16::MAX as f32) as i16).to_le_bytes())?;
        }
    }
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Drawing, Endpoint, Project, INK};
    #[test]
    fn live_frames_match_outputs_survive_edits_and_replace_sources() {
        let graph = serial_patch(&[
            "TEXT FX\nABC\nFRAMERATE 10\nCHARSHIFT 1\nFEEDBACK 1\nSPEED 0",
            "OUT",
        ]);
        let mut engine = Engine::new(&graph, 1000.0);
        for _ in 0..300 {
            engine.sample(true, false);
        }
        let id = graph.nodes[0].id;
        assert_eq!(engine.media_frame(id).unwrap().text(), "DEF");
        assert_eq!(engine.auxiliary[0][Output::Raw as usize], 'D' as u32 as f32);
        let queue = engine.voices[0].monitor.media.as_ref().unwrap();
        let mut latest = None;
        while let Some(frame) = queue.pop() {
            latest = Some(frame);
        }
        assert_eq!(
            latest.as_ref(),
            engine.media_frame(id),
            "preview must catch up even if UI missed frames"
        );
        let mut edited = graph.clone();
        edited.nodes[0].module.char_shift = 2.0;
        let mut next = Engine::new(&edited, 1000.0);
        next.inherit(&mut engine);
        assert_eq!(next.media_frame(id).unwrap().text(), "DEF");
        for _ in 0..300 {
            next.sample(false, false);
        }
        assert_eq!(
            next.media_frame(id).unwrap().text(),
            "DEF",
            "pause must hold the live state"
        );
        edited.nodes[0].module.data = Some(crate::media::text_data("XYZ"));
        let mut replaced = Engine::new(&edited, 1000.0);
        replaced.inherit(&mut next);
        assert_eq!(replaced.media_frame(id).unwrap().text(), "XYZ");
        for _ in 0..300 {
            replaced.sample(true, false);
        }
        replaced.restart();
        replaced.sample(false, false);
        assert_eq!(replaced.media_frame(id).unwrap().text(), "XYZ");
    }

    #[test]
    fn cross_medium_feedback_renders_changes_and_remains_deterministic() {
        let graph = Graph::from_project(&crate::live_media::demo_project());
        let mut a = Engine::new(&graph, 8000.0);
        let mut b = Engine::new(&graph, 8000.0);
        let initial = a.frames.clone();
        let mut energy = 0.0;
        for _ in 0..16000 {
            let x = a.sample(true, false);
            assert_eq!(x, b.sample(true, false));
            assert!(x.is_finite() && x.abs() <= crate::limiter::CEILING);
            energy += x * x;
        }
        assert!(energy > 0.01);
        for (i, voice) in a.voices.iter().enumerate() {
            if crate::live_media::is_live(voice.target.kind) {
                assert_ne!(initial[i], a.frames[i], "each live medium should evolve");
            }
        }
    }

    #[test]
    fn load_meter_settles_and_reports_late_buffers() {
        let mut meter = LoadMeter::default();
        for _ in 0..400 {
            assert!(!meter.buffer(0.001, 0.01).1);
        }
        assert!((meter.load - 0.1).abs() < 0.001);
        assert!(meter.buffer(0.011, 0.01).1, "late buffer");
    }

    #[test]
    fn costly_boxes_stand_out_and_metering_leaves_the_sound_alone() {
        let graph = serial_patch(&["NOISE", "MODAL", "GAIN"]);
        let mut plain = Engine::new(&graph, 48_000.0);
        let mut metered = Engine::new(&graph, 48_000.0);
        metered.metering = true;
        for _ in 0..96_000 {
            assert_eq!(
                plain.sample_stereo(true, false),
                metered.sample_stereo(true, false)
            );
        }
        let cost = |engine: &Engine, i: usize| engine.voices[i].monitor.cost();
        assert_eq!(cost(&plain, 1), 0.0);
        let (gain, modal) = (cost(&metered, 2), cost(&metered, 1));
        assert!(modal > gain, "modal {modal} ns, gain {gain} ns");
    }

    #[test]
    fn watched_outputs_report_even_single_sample_triggers_and_silence() {
        let graph = universal_patch(
            &["CLOCK\n5 Hz", "GAIN\nGAIN 0", "GAIN", "OUT"],
            &[
                (0, 1, None, 1.0, 0.0, crate::model::Mapping::Linear),
                (1, 2, None, 1.0, 0.0, crate::model::Mapping::Linear),
                (2, 3, None, 1.0, 0.0, crate::model::Mapping::Linear),
            ],
        );
        let mut graph = graph;
        graph.edges[0].output = Output::Trigger;
        let mut engine = Engine::new(&graph, 48_000.0);
        let mut plain = Engine::new(&graph, 48_000.0);
        for _ in 0..4800 {
            engine.sample_stereo(true, false);
        }
        assert_eq!(engine.voices[0].monitor.take_peak(Output::Trigger), 0.0);
        engine.watching = true;
        engine.restart();
        // One sample in the whole second.
        for _ in 0..4800 {
            assert_eq!(
                engine.sample_stereo(true, false),
                plain.sample_stereo(true, false)
            );
        }
        assert_eq!(engine.voices[0].monitor.take_peak(Output::Trigger), 1.0);
        assert_eq!(engine.voices[0].monitor.take_peak(Output::Trigger), 0.0);
        assert_eq!(engine.voices[1].monitor.take_peak(Output::Main), 0.0);
    }

    #[test]
    fn volume_ramps_without_steps_and_unity_changes_nothing() {
        let mut volume = Volume::new(1.0, 48_000.0);
        assert!((0..1000).all(|_| volume.next(1.0) == 1.0));
        let mut last = 1.0;
        let mut largest = 0.0f32;
        for _ in 0..9600 {
            let gain = volume.next(0.0);
            largest = largest.max((gain - last).abs());
            last = gain;
        }
        assert!(largest < 0.0015, "largest step {largest}");
        assert!(last < 0.001, "reaches silence within 200 ms: {last}");
    }

    #[test]
    fn a_missing_output_device_falls_back_to_the_default() {
        let names: Vec<String> = ["Speakers", "Headphones"].map(String::from).to_vec();
        assert_eq!(find_device(&names, Some("Headphones")), Some(1));
        assert_eq!(find_device(&names, Some("Unplugged")), None);
        assert_eq!(find_device(&names, None), None);
        assert_eq!(find_device(&[], Some("Speakers")), None);
    }

    #[test]
    fn positions_just_below_zero_do_not_run_past_the_end() {
        let values = ["C3"; 32].join(" ");
        let steps = format!("STEPS\nLENGTH 32\nMODE NOTES\nVALUES {values}");
        let graph = universal_patch(
            &["DC\nVALUE -0.00000001", &steps, "OUT"],
            &[(
                0,
                1,
                Some(Param::Position),
                1.0,
                0.0,
                crate::model::Mapping::Replace,
            )],
        );
        let mut engine = Engine::new(&graph, 48_000.0);
        for _ in 0..100 {
            assert!(engine.sample(true, false).is_finite());
        }
    }

    #[test]
    fn stop_start_is_one_reset_command_even_between_audio_buffers() {
        let shared = Shared::default();
        assert_eq!(shared.take_transport(), (false, false));
        shared.set_playing(true);
        assert_eq!(shared.take_transport(), (true, true));
        assert_eq!(shared.take_transport(), (true, false));
        shared.set_playing(true); // Starting recording while playing must not restart.
        assert_eq!(shared.take_transport(), (true, false));
        shared.set_playing(false);
        shared.set_playing(true); // Stop and Play can both precede the next callback.
        assert_eq!(shared.take_transport(), (true, true));
        shared.set_playing(false);
        assert_eq!(shared.take_transport(), (false, true));
        shared.set_playing(true);
        assert_eq!(shared.take_transport(), (true, true));
    }

    #[test]
    fn complete_restart_replays_catalog_and_cross_medium_patches_exactly() {
        let graphs = crate::catalog::MODULES
            .iter()
            .map(|entry| serial_patch(&["OSC\nGAIN 0.4", entry.example, "OUT"]))
            .chain([
                Graph::from_project(&Project::sequencing_board()),
                Graph::from_project(&crate::sampler::demo_project()),
                Graph::from_project(&crate::live_media::demo_project()),
            ]);
        for graph in graphs {
            let mut engine = Engine::new(&graph, 8000.0);
            let mut fresh = Engine::new(&graph, 8000.0);
            for _ in 0..8000 {
                engine.sample(true, true);
            }
            // Emulate time stopped, when the callback still runs its output fade.
            engine.transport_running = false;
            for _ in 0..1000 {
                engine.sample(false, false);
            }
            engine.restart();
            engine.transport_running = true;
            for _ in 0..2000 {
                assert_eq!(
                    engine.sample_stereo(true, true),
                    fresh.sample_stereo(true, true),
                    "{:?}",
                    graph
                        .nodes
                        .iter()
                        .map(|n| n.module.kind)
                        .collect::<Vec<_>>()
                );
                assert_eq!(engine.auxiliary, fresh.auxiliary);
            }
            assert_eq!(engine.frames, fresh.frames);
        }
    }

    fn serial_patch(labels: &[&str]) -> Graph {
        let mut p = Project::empty();
        let mut last = None;
        for label in labels {
            let id = p.add(
                Drawing::Rectangle {
                    position: [0.0; 2],
                    size: [100.0; 2],
                    text: label.to_string(),
                },
                INK,
            );
            if let Some(previous) = last {
                p.add(
                    Drawing::Arrow {
                        from: Endpoint {
                            output: crate::parser::Output::Main,
                            parameter: None,
                            position: [0.0; 2],
                            attached: Some(previous),
                        },
                        to: Endpoint {
                            output: crate::parser::Output::Main,
                            parameter: None,
                            position: [0.0; 2],
                            attached: Some(id),
                        },
                    },
                    INK,
                );
            }
            last = Some(id);
        }
        Graph::from_project(&p)
    }
    #[test]
    fn keyboard_emits_pitch_gate_trigger_velocity_and_releases_without_losing_pitch() {
        let graph = serial_patch(&["KEYBOARD"]);
        let mut e = Engine::new(&graph, 48000.);
        let m = e.voices[0].monitor.clone();
        m.play_note(Some(69), 0.5);
        e.sample(true, false);
        assert_eq!(e.values[0], 440.);
        assert_eq!(e.auxiliary[0][Output::Gate as usize], 1.);
        assert_eq!(e.auxiliary[0][Output::Trigger as usize], 1.);
        assert!((e.auxiliary[0][Output::Velocity as usize] - 0.5).abs() < 0.01);
        e.sample(true, false);
        assert_eq!(e.auxiliary[0][Output::Trigger as usize], 0.);
        m.play_note(Some(72), 1.);
        e.sample(true, false);
        assert_eq!(e.auxiliary[0][Output::Trigger as usize], 1.);
        m.play_note(None, 0.);
        e.sample(true, false);
        assert_eq!(e.auxiliary[0][Output::Gate as usize], 0.);
        assert_eq!(e.auxiliary[0][Output::Raw as usize], 72.);
        m.play_note(Some(0), 1.);
        e.sample(true, false);
        m.play_note(None, 0.);
        e.sample(true, false);
        assert_eq!(e.auxiliary[0][Output::Raw as usize], 0.);
        m.play_note(Some(60), 1.);
        e.sample(false, false);
        assert_eq!(e.auxiliary[0][Output::Gate as usize], 0.);
    }
    #[test]
    fn stereo_pan_reaches_correct_speaker_and_legacy_mono_is_unchanged() {
        for pan in [-1., 0., 1.] {
            let graph = serial_patch(&["OSC", &format!("PAN\nPAN {pan}"), "OUT"]);
            let mut e = Engine::new(&graph, 48000.);
            let mut energy = [0.; 2];
            for _ in 0..4800 {
                let f = e.sample_stereo(true, false);
                for c in 0..2 {
                    energy[c] += f[c] * f[c];
                }
            }
            if pan < 0. {
                assert!(energy[0] > 1. && energy[1] == 0.);
            } else if pan > 0. {
                assert!(energy[1] > 1. && energy[0] == 0.);
            } else {
                assert!((energy[0] - energy[1]).abs() < 1e-5);
            }
        }
        let mut mono = Engine::new(&serial_patch(&["OSC", "OUT"]), 48000.);
        for _ in 0..1000 {
            let f = mono.sample_stereo(true, false);
            assert_eq!(f[0], f[1]);
        }
        let mut left = Engine::new(
            &universal_patch(
                &["OSC", "OUT"],
                &[(
                    0,
                    1,
                    Some(Param::LeftInput),
                    1.,
                    0.,
                    crate::model::Mapping::Replace,
                )],
            ),
            48000.,
        );
        let mut energy = 0.;
        for _ in 0..1000 {
            let f = left.sample_stereo(true, false);
            assert_eq!(f[1], 0.);
            energy += f[0] * f[0];
        }
        assert!(energy > 0.);
    }
    #[test]
    fn transpose_and_compression_have_expected_gain() {
        let mut e = Engine::new(
            &serial_patch(&["DC\nVALUE 440", "TRANSPOSE\nSEMITONES 12"]),
            48000.,
        );
        e.sample(true, false);
        assert_eq!(e.values[1], 880.);
        let mut e = Engine::new(
            &serial_patch(&[
                "DC\nVALUE 1",
                "COMPRESSOR\nTHRESHOLD 0.25\nRATIO 4\nATTACK 0.001",
            ]),
            48000.,
        );
        for _ in 0..4800 {
            e.sample(true, false);
        }
        assert!((e.values[1] - 0.25f32.powf(0.75)).abs() < 0.001);
        assert!((e.auxiliary[1][Output::Envelope as usize] - e.values[1]).abs() < 1e-6);
    }
    #[test]
    fn instrument_demo_routes_pitch_in_hz_and_renders_stereo() {
        let project = Project::instrument_board();
        let graph = Graph::from_project(&project);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        let mut e = Engine::new(&graph, 48000.);
        let mut energy = [0.; 2];
        for _ in 0..24000 {
            let f = e.sample_stereo(true, false);
            for c in 0..2 {
                energy[c] += f[c] * f[c];
            }
        }
        assert!(energy[1] > 1. && energy[1] > energy[0] * 4.);
        let copy: Project =
            serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
        assert_eq!(graph, Graph::from_project(&copy));
    }

    type TestRoute = (
        usize,
        usize,
        Option<crate::parser::Param>,
        f32,
        f32,
        crate::model::Mapping,
    );
    fn universal_patch(labels: &[&str], routes: &[TestRoute]) -> Graph {
        let mut p = Project::empty();
        let ids: Vec<_> = labels
            .iter()
            .map(|label| {
                p.add(
                    Drawing::Rectangle {
                        position: [0.0; 2],
                        size: [100.0; 2],
                        text: label.to_string(),
                    },
                    INK,
                )
            })
            .collect();
        for &(a, b, parameter, amount, offset, mapping) in routes {
            let id = p.add(
                Drawing::Arrow {
                    from: Endpoint {
                        output: crate::parser::Output::Main,
                        position: [0.0; 2],
                        attached: Some(ids[a]),
                        parameter: None,
                    },
                    to: Endpoint {
                        output: crate::parser::Output::Main,
                        position: [0.0; 2],
                        attached: Some(ids[b]),
                        parameter,
                    },
                },
                INK,
            );
            let e = p.element_mut(id).unwrap();
            e.amount = amount;
            e.offset = offset;
            e.mapping = mapping;
        }
        let g = Graph::from_project(&p);
        assert!(g.warnings.is_empty(), "{:?}", g.warnings);
        g
    }
    #[test]
    fn steps_trigger_tts_through_engine_is_one_shot() {
        use crate::{model::Mapping::Linear, parser::Param};
        let mut graph = universal_patch(
            &["STEPS\nFREQ 1\nGATES 1 0 0 0", "TTS\nSAY hello\nLOOP 1"],
            &[(0, 1, Some(Param::Trigger), 1.0, 0.0, Linear)],
        );
        graph.nodes[1].module.speech_pcm = Some(std::sync::Arc::new(crate::media::Prepared {
            key: 123,
            waveform: vec![],
            side: None,
            notice: None,
            content: crate::media::Content::Audio {
                samples: vec![0.5; 100],
                rate: 1000.0,
            },
        }));
        let mut engine = Engine::new(&graph, 1000.0);
        for i in 0..3000 {
            engine.sample(true, false);
            if i < 100 {
                assert!(engine.values[1] > 0.0, "missing speech at {i}");
            } else {
                assert_eq!(engine.values[1], 0.0, "looped at {i}");
            }
        }
    }

    #[test]
    fn modulation_sums_with_signed_amounts_offsets_and_no_hidden_polarity() {
        use crate::{model::Mapping::Linear, parser::Param::*};
        let g = universal_patch(
            &["DC\nVALUE 2", "DC\nVALUE -0.5", "GAIN\nGAIN 0.25", "OUT"],
            &[
                (0, 2, None, 1.0, 0.0, Linear),
                (1, 2, Some(Amplitude), -2.0, 0.5, Linear),
                (0, 2, Some(Amplitude), 0.25, -0.25, Linear),
                (2, 3, None, 1.0, 0.0, Linear),
            ],
        );
        let mut engine = Engine::new(&g, 48000.0);
        engine.sample(true, false);
        // input 2 × (base .25 + 1 + .5 + .5 - .25) = 4; no CV conversion.
        assert_eq!(engine.values[2], 4.0);
    }
    #[test]
    fn sample_instruments_render_and_replacement_resets_only_playback() {
        for kind in [Kind::Sampler, Kind::Granular] {
            let project = crate::sampler::demo_project();
            let mut graph = Graph::from_project(&project);
            let index = graph
                .nodes
                .iter()
                .position(|n| n.module.kind == kind)
                .unwrap();
            let mut engine = Engine::new(&graph, 48000.0);
            let mut energy = 0.0;
            for _ in 0..12000 {
                engine.sample(true, false);
                energy += engine.values[index].abs();
            }
            assert!(energy > 1.0, "{kind:?} must actually produce sample audio");
            graph.nodes[index].module.data = Some(std::sync::Arc::new(crate::media::Prepared {
                key: u64::MAX,
                content: crate::media::Content::Audio {
                    samples: vec![0.0; 100],
                    rate: 24000.0,
                },
                notice: None,
                waveform: vec![],
                side: None,
            }));
            let mut updated = Engine::new(&graph, 48000.0);
            updated.inherit(&mut engine);
            for _ in 0..1000 {
                updated.sample(true, false);
                assert_eq!(
                    updated.values[index], 0.0,
                    "old grains/audio must not survive sample replacement"
                );
            }
        }
    }

    #[test]
    fn audio_rate_parameter_signal_is_not_smoothed() {
        use crate::{model::Mapping::Linear, parser::Param::*};
        let g = universal_patch(
            &["DC\nVALUE 1", "CLOCK\nFREQ 12000", "VCA\nGAIN 0"],
            &[
                (0, 2, None, 1.0, 0.0, Linear),
                (1, 2, Some(Amplitude), 1.0, 0.0, Linear),
            ],
        );
        let mut engine = Engine::new(&g, 48000.0);
        for expected in [1.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0] {
            engine.sample(false, false);
            assert_eq!(engine.values[2], expected);
        }
    }
    #[test]
    fn frequency_supports_hz_octaves_and_negative_through_zero_values() {
        use crate::{
            model::Mapping::{Linear, Octaves},
            parser::Param::*,
        };
        let g = universal_patch(
            &["DC\nVALUE 1", "OSC\nFREQ 100"],
            &[
                (0, 1, Some(Frequency), 50.0, 0.0, Linear),
                (0, 1, Some(Frequency), 1.0, 0.0, Octaves),
            ],
        );
        let mut e = Engine::new(&g, 48000.0);
        e.sample(false, false);
        assert!((e.voices[1].state.phase - 300.0 / 48000.0).abs() < 1e-7);
        let g = universal_patch(
            &["DC\nVALUE 1", "OSC\nFREQ 100"],
            &[(0, 1, Some(Frequency), -200.0, 0.0, Linear)],
        );
        let mut e = Engine::new(&g, 48000.0);
        e.sample(false, false);
        assert!((e.voices[1].state.phase - (1.0 - 100.0 / 48000.0)).abs() < 1e-7);
    }
    #[test]
    fn any_signal_can_gate_an_envelope_or_trigger_hold() {
        use crate::{model::Mapping::Linear, parser::Param::*};
        let g = universal_patch(
            &[
                "CLOCK\nFREQ 100",
                "ADSR\nA 1 ms\nR 1 ms",
                "DC\nVALUE -2",
                "HOLD",
            ],
            &[
                (0, 1, Some(Gate), 1.0, 0.0, Linear),
                (0, 3, Some(Gate), 1.0, 0.0, Linear),
                (2, 3, None, 1.0, 0.0, Linear),
            ],
        );
        let mut e = Engine::new(&g, 48000.0);
        e.sample(false, false);
        assert!(e.values[1] > 0.0);
        assert_eq!(e.values[3], -2.0);
        for _ in 0..350 {
            e.sample(false, true);
        } // patched Gate overrides keyboard gate
        assert_eq!(e.values[1], 0.0);
    }
    #[test]
    fn feedback_has_exact_one_sample_memory_without_saturation_or_gain_cap() {
        use crate::model::Mapping::Linear;
        let g = universal_patch(
            &["DC\nVALUE 2", "MIX"],
            &[
                (0, 1, None, 1.0, 0.0, Linear),
                (1, 1, None, 2.0, 0.0, Linear),
            ],
        );
        let mut e = Engine::new(&g, 48000.0);
        for expected in [2.0, 6.0, 14.0, 30.0, 62.0] {
            e.sample(false, false);
            assert_eq!(e.values[1], expected);
        }
        for _ in 0..1000 {
            assert!(e.sample(true, false).is_finite());
        }
    }
    #[test]
    fn allpass_preserves_magnitude_and_shifts_phase_at_multiple_sample_rates() {
        for rate in [44100.0, 48000.0, 96000.0] {
            for hz in [80.0, 1000.0, 9000.0] {
                let mut e = Engine::new(
                    &serial_patch(&[&format!("OSC\nFREQ {hz}\nGAIN 1"), "APF\nCUTOFF 1000"]),
                    rate,
                );
                let (mut dry, mut wet, mut correlation) = (0.0f64, 0.0f64, 0.0f64);
                for i in 0..(rate as usize + 4096) {
                    e.sample(false, false);
                    if i >= 4096 {
                        let (x, y) = (e.values[0] as f64, e.values[1] as f64);
                        dry += x * x;
                        wet += y * y;
                        correlation += x * y;
                    }
                }
                assert!(
                    (wet / dry - 1.0).abs() < 0.002,
                    "{rate} Hz / {hz}: {dry} {wet}"
                );
                if hz == 1000.0 {
                    assert!(
                        (correlation / dry).abs() < 0.002,
                        "90 degree phase at cutoff"
                    );
                }
            }
        }
    }

    #[test]
    fn mixer_channels_levels_and_master_are_independent_at_audio_rate() {
        use crate::model::Mapping::Linear;
        use Param::*;
        let g = universal_patch(
            &[
                "DC\nVALUE 1",
                "DC\nVALUE 2",
                "DC\nVALUE 3",
                "DC\nVALUE 4",
                "MIXER\nLEVELA 0.5\nLEVELB -1\nLEVELC 2\nLEVELD 0.25\nGAIN 0.5",
            ],
            &[
                (0, 4, None, 1.0, 0.0, Linear),
                (1, 4, Some(Operand), 1.0, 0.0, Linear),
                (2, 4, Some(InputC), 1.0, 0.0, Linear),
                (3, 4, Some(InputD), 1.0, 0.0, Linear),
            ],
        );
        assert!(g.warnings.is_empty());
        let mut e = Engine::new(&g, 48000.0);
        e.sample(false, false);
        assert_eq!(e.values[4], 2.75);
        let modulated = universal_patch(
            &["OSC\nFREQ 3000\nGAIN 1", "DC\nVALUE 2", "MIX4\nLEVELD 0"],
            &[
                (0, 2, Some(LevelD), 1.0, 0.0, Linear),
                (1, 2, Some(InputD), 1.0, 0.0, Linear),
            ],
        );
        let mut e = Engine::new(&modulated, 48000.0);
        for _ in 0..512 {
            e.sample(false, false);
            assert!((e.values[2] - 2.0 * e.values[0]).abs() < 1e-6);
        }
    }

    #[test]
    fn lpg_closes_darkens_and_has_a_release_tail() {
        use crate::model::Mapping::Linear;
        let mut e = Engine::new(
            &universal_patch(
                &[
                    "DC\nVALUE 1",
                    "DC\nVALUE 0",
                    "LPG\nATTACK 1 ms\nRELEASE 20 ms",
                ],
                &[
                    (0, 2, None, 1.0, 0.0, Linear),
                    (1, 2, Some(Param::Gate), 1.0, 0.0, Linear),
                ],
            ),
            48000.0,
        );
        for _ in 0..100 {
            e.sample(false, false);
            assert_eq!(e.values[2], 0.0);
        }
        e.voices[1].target.value = 1.0;
        e.voices[1].state.smooth.value = 1.0;
        for _ in 0..1000 {
            e.sample(false, false);
        }
        assert!(e.values[2] > 0.99);
        e.voices[1].target.value = 0.0;
        e.voices[1].state.smooth.value = 0.0;
        for _ in 0..960 {
            e.sample(false, false);
        }
        assert!((0.34..0.40).contains(&e.values[2]));
        for _ in 0..9600 {
            e.sample(false, false);
        }
        assert!(e.values[2] < 0.0001);

        let energy = |gate: f32| {
            let mut e = Engine::new(
                &serial_patch(&[
                    "OSC\nFREQ 3000\nGAIN 1",
                    &format!("LPG\nGATE {gate}\nATTACK 1 ms"),
                ]),
                48000.0,
            );
            let mut sum = 0.0;
            for i in 0..12000 {
                e.sample(false, false);
                if i >= 6000 {
                    sum += e.values[1] * e.values[1];
                }
            }
            sum
        };
        // Closing changes spectrum as well as gain: substantially more than
        // the 0.2² energy reduction a plain amplifier would produce.
        assert!(energy(0.2) < energy(1.0) * 0.001);
    }

    #[test]
    fn comb_impulse_is_delayed_with_damped_feedback_repeats() {
        let mut e = Engine::new(
            &serial_patch(&[
                "DC\nVALUE 1",
                "COMB\nTIME 1 ms\nFEEDBACK 0.5\nCUTOFF 20000\nMIX 1",
            ]),
            48000.0,
        );
        let mut samples = Vec::new();
        for i in 0..192 {
            if i == 1 {
                e.voices[0].target.value = 0.0;
                e.voices[0].state.smooth.value = 0.0;
            }
            e.sample(false, false);
            samples.push(e.values[1]);
        }
        assert!(samples[..48].iter().all(|v| v.abs() < 1e-6));
        assert!((samples[48] - 1.0).abs() < 1e-5);
        assert!(samples[96] > 0.4 && samples[96] < 0.5);
        assert!(samples[144] > 0.15 && samples[144] < samples[96]);
    }

    #[test]
    fn follower_tracks_absolute_amplitude_with_separate_attack_and_release() {
        let mut e = Engine::new(
            &serial_patch(&["DC\nVALUE -1", "FOLLOWER\nATTACK 10 ms\nRELEASE 100 ms"]),
            48000.0,
        );
        for _ in 0..480 {
            e.sample(false, false);
        }
        assert!((e.values[1] - (1.0 - (-1.0f32).exp())).abs() < 0.001);
        for _ in 0..4800 {
            e.sample(false, false);
        }
        let before = e.values[1];
        e.voices[0].target.value = 0.0;
        e.voices[0].state.smooth.value = 0.0;
        for _ in 0..4800 {
            e.sample(false, false);
        }
        assert!((e.values[1] / before - (-1.0f32).exp()).abs() < 0.001);
    }

    #[test]
    fn reducer_holds_samples_and_random_sources_are_independent() {
        let mut e = Engine::new(
            &serial_patch(&["OSC\nFREQ 1000\nGAIN 1", "REDUCE\nRATE 12000"]),
            48000.0,
        );
        let mut held = 0.0;
        for i in 0..64 {
            e.sample(false, false);
            if i % 4 == 0 {
                held = e.values[0];
            }
            assert_eq!(e.values[1], held);
        }
        e.voices[1].target.frequency = 0.0;
        e.voices[1].state.smooth.frequency = 0.0;
        e.sample(false, false);
        let frozen = e.values[1];
        for _ in 0..32 {
            e.sample(false, false);
            assert_eq!(e.values[1], frozen);
        }

        let mut e = Engine::new(
            &universal_patch(&["RANDOM\nRATE 12000", "RANDOM\nRATE 12000"], &[]),
            48000.0,
        );
        let mut previous = [0.0; 2];
        for i in 0..32 {
            e.sample(false, false);
            assert_ne!(e.values[0], e.values[1]);
            assert!(e.values.iter().all(|v| (-1.0..=1.0).contains(v)));
            if i % 4 == 0 {
                previous.copy_from_slice(&e.values);
            } else {
                assert_eq!(e.values, previous);
            }
        }
    }

    #[test]
    fn crossfade_endpoints_and_offset_conversion_are_exact() {
        use crate::model::Mapping::Linear;
        for mix in [0.0, 0.25, 1.0] {
            let mut e = Engine::new(
                &universal_patch(
                    &[
                        "DC\nVALUE -1",
                        "DC\nVALUE 1",
                        &format!("XFADE\nMIX {mix}"),
                        "OFFSET\nGAIN 0.5\nVALUE 0.5",
                    ],
                    &[
                        (0, 2, None, 1.0, 0.0, Linear),
                        (1, 2, Some(Param::Operand), 1.0, 0.0, Linear),
                        (2, 3, None, 1.0, 0.0, Linear),
                    ],
                ),
                48000.0,
            );
            e.sample(false, false);
            assert_eq!(e.values[2], 2.0 * mix - 1.0);
            assert_eq!(e.values[3], mix);
        }
    }

    #[test]
    fn every_exposed_parameter_accepts_a_signal_and_runs() {
        use crate::model::Mapping::Linear;
        for entry in crate::catalog::MODULES {
            for &param in entry.kind.parameters() {
                let mut routes = vec![
                    (0, 1, Some(param), param.default_amount(), 0.0, Linear),
                    (1, 2, None, 1.0, 0.0, Linear),
                ];
                if entry.kind.has_input() {
                    routes.push((0, 1, None, 1.0, 0.0, Linear));
                }
                let g = universal_patch(&["OSC\nFREQ 110", entry.example, "OUT"], &routes);
                let mut e = Engine::new(&g, 48000.0);
                for _ in 0..2000 {
                    assert!(
                        e.sample(true, false).is_finite(),
                        "{} {:?}",
                        entry.code,
                        param
                    );
                }
            }
        }
    }
    #[test]
    fn independent_cutoff_and_resonance_match_explicit_base_values() {
        use crate::{model::Mapping::Linear, parser::Param::*};
        let g = universal_patch(
            &[
                "DC\nVALUE 1",
                "OSC\nFREQ 440",
                "LPF\nCUTOFF 800\nQ 0.7",
                "OUT",
            ],
            &[
                (1, 2, None, 1.0, 0.0, Linear),
                (0, 2, Some(Cutoff), 300.0, 0.0, Linear),
                (0, 2, Some(Resonance), 1.3, 0.0, Linear),
                (2, 3, None, 1.0, 0.0, Linear),
            ],
        );
        let mut modulated = Engine::new(&g, 48000.0);
        let mut reference = Engine::new(
            &serial_patch(&["OSC\nFREQ 440", "LPF\nCUTOFF 1100\nQ 2", "OUT"]),
            48000.0,
        );
        for _ in 0..4000 {
            assert!((modulated.sample(true, false) - reference.sample(true, false)).abs() < 1e-6);
        }
    }
    fn rms(graph: &Graph) -> f32 {
        let mut e = Engine::new(graph, 48000.0);
        let mut sum = 0.0;
        for i in 0..24000 {
            let s = e.sample(true, true);
            assert!(s.is_finite() && s.abs() <= crate::limiter::CEILING);
            if i > 12000 {
                sum += s * s;
            }
        }
        (sum / 12000.0).sqrt()
    }
    #[test]
    fn expanded_catalog_runs_and_filters_have_distinct_responses() {
        for entry in crate::catalog::MODULES {
            let graph = serial_patch(&["OSC\n220 Hz", entry.example, "OUT"]);
            let level = rms(&graph);
            assert!(level.is_finite(), "{}", entry.code);
        }
        let pass = rms(&serial_patch(&["OSC\n1000 Hz", "BPF\n1000 Hz\nQ 4", "OUT"]));
        let reject = rms(&serial_patch(&[
            "OSC\n1000 Hz",
            "NOTCH\n1000 Hz\nQ 4",
            "OUT",
        ]));
        assert!(
            pass > 0.05 && reject < pass * 0.05,
            "pass={pass} notch={reject}"
        );
    }
    #[test]
    fn sequencing_board_routes_pitch_gates_and_scopes_and_restarts() {
        let graph = Graph::from_project(&Project::sequencing_board());
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        let steps = graph
            .nodes
            .iter()
            .position(|n| n.module.kind == Kind::Steps)
            .unwrap();
        let osc = graph
            .nodes
            .iter()
            .position(|n| n.module.kind == Kind::Osc)
            .unwrap();
        let mut engine = Engine::new(&graph, 48000.0);
        engine.sample(true, false);
        let pitch = crate::sequence::hz(48.0);
        assert!((engine.values[steps] - pitch).abs() < 1e-5);
        assert_eq!(engine.auxiliary[steps][Output::Gate as usize], 1.0);
        assert!((engine.voices[osc].state.phase - pitch / 48000.0).abs() < 1e-6);
        for _ in 0..30000 {
            engine.sample(true, false);
        }
        assert!(engine.voices[steps].state.sequence.index > 0);
        let phase = engine.voices[steps].state.sequence.phase;
        engine.transport_running = false;
        for _ in 0..1000 {
            engine.sample(false, false);
        }
        assert_eq!(engine.voices[steps].state.sequence.phase, phase);
        engine.restart();
        engine.transport_running = true;
        engine.sample(true, false);
        assert_eq!(engine.voices[steps].state.sequence.index, 0);
        assert!((engine.values[steps] - pitch).abs() < 1e-5);
    }
    #[test]
    fn named_output_feedback_reads_previous_sample_of_that_port() {
        use crate::model::Mapping::Linear;
        let mut graph = universal_patch(
            &["CLOCK\nFREQ 12000", "GAIN"],
            &[(0, 1, None, 1.0, 0.0, Linear)],
        );
        graph.edges[0].output = Output::Phase;
        graph.edges[0].feedback = true;
        let mut e = Engine::new(&graph, 48000.0);
        for expected in [0.0, 0.0, 0.25, 0.5, 0.75, 0.0] {
            e.sample(true, false);
            assert!((e.values[1] - expected).abs() < 1e-6);
        }
    }
    #[test]
    fn replace_base_and_math_modules_do_not_silently_add_offsets() {
        use crate::model::Mapping::{Linear, Replace};
        let graph = universal_patch(
            &[
                "DC\nVALUE -2",
                "DC\nVALUE 3",
                "MULTIPLY\nBINPUT 9",
                "COMPARE\nTHRESHOLD -5",
                "SWITCH\nBINPUT 7\nSELECT 1",
            ],
            &[
                (0, 2, None, 1.0, 0.0, Linear),
                (1, 2, Some(Param::Operand), 1.0, 0.0, Replace),
                (2, 3, None, 1.0, 0.0, Linear),
                (2, 4, None, 1.0, 0.0, Linear),
            ],
        );
        let mut e = Engine::new(&graph, 48000.0);
        e.sample(true, false);
        assert_eq!(e.values[2], -6.0);
        assert_eq!(e.values[3], 0.0);
        assert_eq!(e.values[4], 7.0);
    }
    #[test]
    fn editing_step_rows_updates_running_voice_without_reset() {
        let graph = universal_patch(&["STEPS\nGATES 1 0\nROW 0 0"], &[]);
        let mut old = Engine::new(&graph, 48000.);
        old.sample(true, false);
        assert_eq!(old.auxiliary[0][Output::Row2 as usize], 0.);
        let mut updated = graph.clone();
        std::sync::Arc::make_mut(&mut updated.nodes[0].module.step_rows)[0][0] = true;
        let mut new = Engine::new(&updated, 48000.);
        new.inherit(&mut old);
        new.sample(true, false);
        assert_eq!(new.auxiliary[0][Output::Row2 as usize], 1.);
        assert_eq!(new.voices[0].state.sequence.index, 0);
    }
    #[test]
    fn editing_a_pattern_preserves_sequence_position() {
        let graph = Graph::from_project(&Project::sequencing_board());
        let mut old = Engine::new(&graph, 48000.0);
        for _ in 0..30000 {
            old.sample(true, false);
        }
        let steps = graph
            .nodes
            .iter()
            .position(|n| n.module.kind == Kind::Steps)
            .unwrap();
        let index = old.voices[steps].state.sequence.index;
        let mut updated = graph.clone();
        std::sync::Arc::make_mut(&mut updated.nodes[steps].module.pattern).values[index] = 69.0;
        let mut new = Engine::new(&updated, 48000.0);
        new.inherit(&mut old);
        new.sample(true, false);
        assert_eq!(new.voices[steps].state.sequence.index, index);
        assert_eq!(new.values[steps], 440.0);
    }
    #[test]
    fn min_max_and_wrap_handle_signed_inputs_and_parameter_routes() {
        use crate::{model::Mapping::Replace, parser::Param};
        for (module, expected) in [("MIN", -0.25), ("MAX", 0.75)] {
            let graph = universal_patch(
                &["DC\nVALUE 0.75", "DC\nVALUE -0.25", module],
                &[
                    (0, 2, None, 1.0, 0.0, Replace),
                    (1, 2, Some(Param::Operand), 1.0, 0.0, Replace),
                ],
            );
            let mut engine = Engine::new(&graph, 48000.0);
            engine.sample(true, false);
            assert_eq!(engine.values[2], expected);
        }
        for (input, expected) in [(1.25, -0.75), (-1.25, 0.75), (1.1, -0.9), (0.25, 0.25)] {
            let source = format!("DC\nVALUE {input}");
            let mut engine = Engine::new(&serial_patch(&[&source, "WRAP\nDRIVE 1"]), 48000.0);
            for _ in 0..3000 {
                engine.sample(true, false);
            }
            let value = engine.values[1];
            assert!((value - expected).abs() < 1e-3, "{input}: {value}");
        }
    }

    #[test]
    fn tremolo_depth_and_rate_control_the_amplitude_cycle() {
        for (depth, expected_min) in [(0.0, 1.0), (0.5, 0.5), (1.0, 0.0)] {
            let label = format!("TREMOLO\nRATE 4\nMIX {depth}");
            let mut engine = Engine::new(&serial_patch(&["DC\nVALUE 1", &label]), 48000.0);
            let mut min = f32::MAX;
            let mut max = f32::MIN;
            for _ in 0..12000 {
                engine.sample(true, false);
                min = min.min(engine.values[1]);
                max = max.max(engine.values[1]);
            }
            assert!((min - expected_min).abs() < 0.001);
            assert!((max - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn dc_block_rejects_constant_offset_and_preserves_audio() {
        let mut engine = Engine::new(&serial_patch(&["DC\nVALUE 1", "DCBLOCK"]), 48000.0);
        engine.sample(true, false);
        assert!(engine.values[1] > 0.9);
        for _ in 0..48000 {
            engine.sample(true, false);
        }
        assert!(engine.values[1].abs() < 0.0001);
        let dry = rms(&serial_patch(&["OSC\nFREQ 1000", "OUT"]));
        let wet = rms(&serial_patch(&["OSC\nFREQ 1000", "DCBLOCK", "OUT"]));
        assert!((wet / dry - 1.0).abs() < 0.02);
    }

    #[test]
    fn noise_gate_opens_and_releases_without_zero_crossing_chatter() {
        let graph = serial_patch(&[
            "DC\nVALUE 1",
            "NOISEGATE\nTHRESHOLD 0.1\nATTACK 2 ms\nRELEASE 10 ms",
        ]);
        let mut engine = Engine::new(&graph, 48000.0);
        engine.sample(true, false);
        assert!(engine.values[1] > 0.0 && engine.values[1] < 0.02);
        for _ in 0..4800 {
            engine.sample(true, false);
        }
        assert!(engine.values[1] > 0.99);
        // A quiet signal closes the gate after the detector and gain release.
        engine.voices[0].target.value = 0.01;
        for _ in 0..24000 {
            engine.sample(true, false);
        }
        assert!(engine.values[1].abs() < 0.0001);
        let dry = rms(&serial_patch(&["OSC\nFREQ 1000", "OUT"]));
        let gated = rms(&serial_patch(&[
            "OSC\nFREQ 1000",
            "NOISEGATE\nTHRESHOLD 0.1\nATTACK 2 ms\nRELEASE 10 ms",
            "OUT",
        ]));
        assert!(gated > dry * 0.95);
    }

    #[test]
    fn all_sources_use_the_same_body_routing_and_polarity() {
        let graph = serial_patch(&["LFO", "INVERT", "GAIN", "LPF", "OUT"]);
        assert!(graph.edges.iter().all(|e| e.parameter.is_none()));
        let mut e = Engine::new(&serial_patch(&["DC\nVALUE 0.5", "INVERT", "OUT"]), 48000.0);
        for _ in 0..100 {
            e.sample(true, false);
        }
        assert_eq!(e.values[0], 0.5);
        assert_eq!(e.values[1], -0.5);
        assert!(rms(&serial_patch(&["LFO\nFREQ 220", "OUT"])) > 0.1);
    }
    #[test]
    fn hold_samples_at_its_rate_and_slew_glides() {
        let mut e = Engine::new(
            &serial_patch(&["DC\nVALUE 1", "HOLD\nRATE 10 Hz", "OUT"]),
            48000.0,
        );
        for _ in 0..4000 {
            e.sample(true, false);
            assert_eq!(e.values[1], 0.0);
        }
        for _ in 0..1000 {
            e.sample(true, false);
        }
        assert_eq!(e.values[1], 1.0);
        let mut e = Engine::new(
            &serial_patch(&["DC\nVALUE 1", "SLEW\nTIME 0.1", "OUT"]),
            48000.0,
        );
        e.sample(true, false);
        assert!(e.values[1] > 0.0 && e.values[1] < 0.001);
        for _ in 0..4800 {
            e.sample(true, false);
        }
        assert!((e.values[1] - 0.632).abs() < 0.01);
    }
    #[test]
    fn arbitrary_cycles_and_self_modulation_stay_finite() {
        let mut p = Project::planning_board();
        let initial = Graph::from_project(&p);
        let filter = initial
            .nodes
            .iter()
            .find(|n| n.module.kind == Kind::Lpf)
            .unwrap()
            .id;
        let osc = initial
            .nodes
            .iter()
            .find(|n| n.module.kind == Kind::Osc)
            .unwrap()
            .id;
        for (a, b) in [(filter, filter), (osc, osc), (filter, osc)] {
            let id = p.add(
                Drawing::Arrow {
                    from: Endpoint {
                        output: crate::parser::Output::Main,
                        parameter: None,
                        position: [0.0; 2],
                        attached: Some(a),
                    },
                    to: Endpoint {
                        output: crate::parser::Output::Main,
                        parameter: None,
                        position: [0.0; 2],
                        attached: Some(b),
                    },
                },
                INK,
            );
            p.element_mut(id).unwrap().amount = -0.95;
            if b == osc {
                p.target_parameter(id, crate::parser::Param::Frequency, -100.0);
            }
        }
        let graph = Graph::from_project(&p);
        assert!(graph.edges.iter().filter(|e| e.feedback).count() >= 3);
        assert!(graph
            .edges
            .iter()
            .any(|e| e.from == e.to && e.parameter.is_some()));
        assert_eq!(graph.order.len(), graph.nodes.len());
        let mut e = Engine::new(&graph, 48000.0);
        let mut energy = 0.0;
        for _ in 0..96000 {
            let x = e.sample(true, false);
            assert!(x.is_finite() && x.abs() <= crate::limiter::CEILING);
            energy += x * x;
        }
        assert!(energy > 1.0);
    }
    #[test]
    fn external_feedback_extends_a_delay_tail() {
        let mut graph =
            serial_patch(&["OSC\n220 Hz", "DELAY\nTIME 50 ms\nFEEDBACK 0\nMIX 1", "OUT"]);
        let mut dry = Engine::new(&graph, 48000.0);
        graph.edges.push(crate::graph::Edge {
            conversion: crate::media::Conversion::Direct,
            id: 999,
            from: 1,
            output: Output::Main,
            to: 1,
            parameter: None,
            offset: 0.0,
            mapping: crate::model::Mapping::Linear,
            feedback: true,
            gain: 0.9,
            copy: None,
            stereo: false,
        });
        let mut wet = Engine::new(&graph, 48000.0);
        for _ in 0..24000 {
            dry.sample(true, false);
            wet.sample(true, false);
        }
        dry.voices[0].target.amplitude = 0.0;
        wet.voices[0].target.amplitude = 0.0;
        let mut dry_energy = 0.0;
        let mut wet_energy = 0.0;
        for i in 0..24000 {
            let a = dry.sample(true, false);
            let b = wet.sample(true, false);
            if i > 12000 {
                dry_energy += a * a;
                wet_energy += b * b;
            }
        }
        assert!(
            wet_energy > 0.001 && wet_energy > dry_energy * 10.0,
            "dry={dry_energy} feedback={wet_energy}"
        );
    }
    #[test]
    fn starter_patch_produces_bounded_audio() {
        let level = rms(&Graph::from_project(&Project::default()));
        assert!(level > 0.01 && level < 0.3, "rms={level}");
    }
    #[test]
    fn incomplete_graph_is_silent() {
        assert_eq!(rms(&serial_patch(&["OSC", "LPF"])), 0.0);
    }
    #[test]
    fn filters_attenuate_the_correct_frequencies() {
        let dry = rms(&serial_patch(&["OSC\n220 Hz", "OUT"]));
        let low = rms(&serial_patch(&["OSC\n220 Hz", "LPF\n30 Hz", "OUT"]));
        let high = rms(&serial_patch(&["OSC\n220 Hz", "HPF\n6000 Hz", "OUT"]));
        assert!(low < dry * 0.1);
        assert!(high < dry * 0.1);
    }
    #[test]
    fn all_processors_run_and_parameter_changes_are_continuous() {
        for name in [
            "NOISE",
            "VCA",
            "DELAY\nFEEDBACK 0.92",
            "MIX",
            "HPF",
            "LPF\nQ 10",
            "LFO",
            "ADSR",
        ] {
            let g = serial_patch(&["OSC", name, "OUT"]);
            assert!(rms(&g).is_finite());
        }
        let g = serial_patch(&["OSC\n220 Hz", "OUT"]);
        let mut old = Engine::new(&g, 48000.0);
        let mut last = 0.0;
        for _ in 0..10000 {
            last = old.sample(true, false);
        }
        let mut next = Engine::new(&serial_patch(&["OSC\n880 Hz\nSQUARE", "OUT"]), 48000.0);
        next.inherit(&mut old);
        // The limiter's delay first plays out the old patch; then they join without a step.
        for i in 0..=next.limiter.latency() {
            let sample = next.sample(true, false);
            assert!((sample - last).abs() < 0.035, "sample {i}");
            last = sample;
        }
    }
    #[test]
    fn the_output_is_clean_below_the_ceiling_and_never_above_it() {
        // A 220 Hz sine at half level arrives at half level: no saturation, no scaling.
        let mut engine = Engine::new(&serial_patch(&["OSC\n220 Hz\nAMP 0.5", "OUT"]), 48000.0);
        for _ in 0..48_000 {
            engine.sample(true, false);
        }
        let (mut s, mut c, mut power, mut peak) = (0.0f64, 0.0f64, 0.0f64, 0.0f32);
        for i in 0..48_000 {
            let x = engine.sample(true, false);
            let angle = i as f64 * std::f64::consts::TAU * 220.0 / 48_000.0;
            s += x as f64 * angle.sin();
            c += x as f64 * angle.cos();
            power += (x as f64).powi(2);
            peak = peak.max(x.abs());
        }
        assert!((peak - 0.5).abs() < 0.001, "{peak}");
        let fundamental = (s * s + c * c) * 2.0 / 48_000.0;
        let distortion = ((power - fundamental).max(0.0) / power).sqrt();
        assert!(distortion < 1e-3, "{distortion}");

        let mut p = Project::empty();
        let add = |p: &mut Project, text: &str| {
            p.add(
                Drawing::Rectangle {
                    position: [0.0; 2],
                    size: [100.0; 2],
                    text: text.into(),
                },
                INK,
            )
        };
        let noise = add(&mut p, "NOISE");
        let gain = add(&mut p, "GAIN\nGAIN 1.3");
        let out = add(&mut p, "OUT\nGAIN 50");
        for (a, b) in [(noise, gain), (gain, gain), (gain, out)] {
            let end = |id| crate::model::Endpoint {
                position: [0.0; 2],
                attached: Some(id),
                output: Output::Main,
                parameter: None,
            };
            p.add(
                Drawing::Arrow {
                    from: end(a),
                    to: end(b),
                },
                INK,
            );
        }
        let mut engine = Engine::new(&Graph::from_project(&p), 48000.0);
        for _ in 0..48_000 {
            for x in engine.sample_stereo(true, false) {
                assert!(x.is_finite() && x.abs() <= crate::limiter::CEILING);
            }
        }
    }
    #[test]
    fn adsr_releases_and_delay_has_a_tail() {
        let g = serial_patch(&["ADSR\nA 0.01\nD 0.01\nR 0.01", "OUT"]);
        let mut e = Engine::new(&g, 48000.0);
        for _ in 0..4800 {
            e.sample(true, true);
        }
        assert!((e.voices[0].state.envelope - 0.7).abs() < 0.01);
        for _ in 0..4800 {
            e.sample(true, false);
        }
        assert_eq!(e.voices[0].state.envelope, 0.0);
        let g = serial_patch(&["OSC", "DELAY\nTIME 0.1\nMIX 1", "OUT"]);
        let mut e = Engine::new(&g, 48000.0);
        for _ in 0..4000 {
            assert_eq!(e.sample(true, false), 0.0);
        }
        assert!((4000..8000).any(|_| e.sample(true, false).abs() > 0.01));
    }
}
