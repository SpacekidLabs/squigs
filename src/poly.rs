//! Poly voices: a frame that is played as many copies of itself, one per note. Its
//! notes come from a KEYBOARD or PIANO ROLL outside it; everything else that goes in
//! reaches all copies, and what comes out of them is added up.
use crate::{
    frames::Frame,
    graph::{Edge, Graph, Node},
    model::{Drawing, Id, Project},
    parser::{Kind, Module, Output, OUTPUTS},
};

pub const MOST: usize = 8;
/// Copies are told apart from the original by the top bits of their ID.
const SHIFT: u32 = 48;
/// Quieter than −100 dB a released copy may sleep.
const SILENCE: f32 = 1.0e-5;

/// The box a node was made from.
pub fn original(id: Id) -> Id {
    id & ((1 << SHIFT) - 1)
}
/// Different for every copy, and what it always was for everything else.
pub fn seed(id: Id) -> u32 {
    (id as u32) ^ ((id >> SHIFT) as u32).wrapping_mul(0x9E37_79B9)
}

/// One copy of a voice.
#[derive(Clone, Debug, PartialEq)]
pub struct CopyOf {
    /// The node that hands out notes, and which of them this copy plays.
    pub player: usize,
    pub index: usize,
    pub nodes: Vec<usize>,
    /// What leaves it.
    pub outs: Vec<(usize, Output)>,
    /// How long it has to be silent before it sleeps, in seconds.
    pub hold: f32,
}

fn notes_of(kind: Kind, output: Output) -> Option<usize> {
    let keyboard = kind == Kind::Keyboard;
    if !keyboard && kind != Kind::PianoRoll {
        return None;
    }
    match output {
        Output::Main => Some(0),
        Output::Gate => Some(1),
        Output::Trigger => Some(2),
        Output::Velocity => Some(3),
        _ => output.voice().map(|(_, port)| port),
    }
}
fn voice_output(voice: usize, port: usize) -> Output {
    crate::parser::VOICE_OUTPUTS[voice][port]
}

/// Replaces the contents of every poly frame by its copies.
pub fn expand(project: &Project, g: &mut Graph) {
    let mut done: Vec<Id> = vec![];
    for e in &project.elements {
        let Some(group) = e.group.as_ref().filter(|group| group.voices > 1) else {
            continue;
        };
        let name = match &e.drawing {
            Drawing::Rectangle { text, .. } => text.lines().next().unwrap_or("").to_owned(),
            _ => String::new(),
        };
        if group.members.iter().any(|id| done.contains(id)) {
            g.warnings.push(format!(
                "Frame {name}: voices inside voices are not possible; it plays one."
            ));
            continue;
        }
        if let Err(reason) = expand_frame(g, e.id, group) {
            g.warnings.push(format!("Frame {name}: {reason}"));
        } else {
            done.extend(&group.members);
        }
    }
}
fn expand_frame(g: &mut Graph, frame: Id, group: &Frame) -> Result<(), &'static str> {
    let voices = (group.voices as usize).min(MOST);
    let members: Vec<usize> = (0..g.nodes.len())
        .filter(|i| group.members.contains(&g.nodes[*i].id))
        .collect();
    if members.is_empty()
        || g.nodes
            .iter()
            .any(|n| n.id >> SHIFT != 0 && n.copy.is_none())
    {
        return Err("there is nothing in it that could be played.");
    }
    let enters = |e: &Edge| members.contains(&e.to) && !members.contains(&e.from);
    let source = g
        .edges
        .iter()
        .find(|e| enters(e) && notes_of(g.nodes[e.from].module.kind, e.output).is_some())
        .map(|e| e.from)
        .ok_or("its voices need notes. Connect a KEYBOARD or PIANO ROLL outside it.")?;

    let kind = g.nodes[source].module.kind;
    let player = g.nodes.len();
    g.nodes.push(Node {
        // After the IDs of all copies of boxes.
        id: frame | (((MOST + 1) as Id) << SHIFT),
        module: Module::new(Kind::Voices),
        copy: None,
        stereo: false,
        notes: Some((source, voices)),
    });
    // Where each member is in each copy; the first copy is the original.
    let mut places = vec![members.clone()];
    for voice in 1..voices {
        let mut copies = vec![];
        for &i in &members {
            let mut node = g.nodes[i].clone();
            node.id |= (voice as Id) << SHIFT;
            copies.push(g.nodes.len());
            g.nodes.push(node);
        }
        places.push(copies);
    }
    let first = g.copies.len();
    for (index, nodes) in places.iter().enumerate() {
        for &i in nodes {
            g.nodes[i].copy = Some(first + index);
        }
        g.copies.push(CopyOf {
            player,
            index,
            nodes: nodes.clone(),
            outs: vec![],
            hold: nodes
                .iter()
                .map(|i| tail(&g.nodes[*i].module))
                .fold(0.1, f32::max),
        });
    }
    let place = |i: usize, voice: usize| {
        members
            .iter()
            .position(|m| *m == i)
            .map_or(i, |at| places[voice][at])
    };
    let mut edges = vec![Edge {
        id: 0,
        from: source,
        output: Output::Main,
        to: player,
        parameter: None,
        feedback: false,
        gain: 1.0,
        offset: 0.0,
        mapping: Default::default(),
        conversion: Default::default(),
        copy: None,
        stereo: false,
    }];
    for e in &g.edges {
        let (inside, outside) = (members.contains(&e.to), members.contains(&e.from));
        if !inside && !outside {
            edges.push(e.clone());
            continue;
        }
        for voice in 0..voices {
            let mut copy = e.clone();
            copy.from = place(e.from, voice);
            copy.to = place(e.to, voice);
            if inside && e.from == source {
                if let Some(port) = notes_of(kind, e.output) {
                    copy.from = player;
                    copy.output = voice_output(voice, port);
                }
            }
            // What is heard outside is what a stolen voice fades.
            let heard = outside && (!inside || g.nodes[e.to].module.kind == Kind::Out);
            if heard {
                copy.copy = Some(first + voice);
                g.copies[first + voice].outs.push((copy.from, copy.output));
            }
            edges.push(copy);
        }
    }
    g.edges = edges;
    Ok(())
}
/// How long a module may be silent and still have something to say.
fn tail(m: &Module) -> f32 {
    match m.kind {
        Kind::Delay | Kind::Comb => 2.2,
        Kind::Reverb => 0.5,
        Kind::LineMotion => m.time + 0.1,
        _ => 0.1,
    }
}

/// A copy while it plays.
#[derive(Clone, Debug)]
pub struct Playing {
    pub asleep: bool,
    /// Woken in this sample.
    pub woken: bool,
    pub gain: f32,
    gate: bool,
    quiet: f32,
}
impl Default for Playing {
    fn default() -> Self {
        Self {
            asleep: true,
            woken: false,
            gain: 1.0,
            gate: false,
            quiet: 0.0,
        }
    }
}
impl Playing {
    /// Called after each sample; true when the copy has just fallen asleep.
    pub fn rest(&mut self, level: f32, hold: f32, rate: f32) -> bool {
        self.woken = false;
        if self.asleep {
            return false;
        }
        self.quiet = if self.gate || level > SILENCE {
            0.0
        } else {
            self.quiet + 1.0 / rate
        };
        self.asleep = self.quiet >= hold;
        self.asleep
    }
}

/// What a source plays in this sample.
pub struct Heard<'a> {
    /// Held keys of a KEYBOARD, as bits, and their velocities.
    pub keys: [u64; 2],
    pub velocity: &'a dyn Fn(u8) -> f32,
    /// The source's outputs.
    pub ports: &'a [f32; OUTPUTS],
    pub roll: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Note {
    key: u16,
    hz: f32,
    velocity: f32,
}
#[derive(Clone, Copy, Default)]
struct Voice {
    key: Option<u16>,
    hz: f32,
    velocity: f32,
    gate: bool,
    /// A sample without a gate before the note, so that envelopes start again.
    low: bool,
    trigger: bool,
    /// The shortest a note gets, in samples.
    least: f32,
    started: u32,
    released: u32,
    waiting: Option<Note>,
}

/// Hands notes to copies.
#[derive(Clone, Copy, Default)]
pub struct Player {
    voices: [Voice; MOST],
    keys: [u64; 2],
    slots: [bool; MOST],
    signal: bool,
    clock: u32,
}
/// The note a KEYBOARD's own Gate and Note play.
const SIGNAL: u16 = 128;
const SLOT: u16 = 200;

impl Player {
    pub fn process(
        &mut self,
        heard: &Heard,
        copies: &mut [Playing],
        rate: f32,
        ports: &mut [f32; OUTPUTS],
    ) {
        if heard.roll {
            for slot in 0..MOST {
                let port = |k: usize| heard.ports[voice_output(slot, k) as usize];
                let gate = port(1) >= 0.5;
                let key = SLOT + slot as u16;
                if gate && (!self.slots[slot] || port(2) >= 0.5) {
                    let (hz, velocity) = (port(0), port(3));
                    self.on(Note { key, hz, velocity }, copies, rate);
                } else if !gate && self.slots[slot] {
                    self.off(key);
                }
                self.slots[slot] = gate;
                self.bend(key, port(0));
            }
        } else {
            for word in 0..2 {
                let mut changed = heard.keys[word] ^ self.keys[word];
                while changed != 0 {
                    let bit = changed.trailing_zeros();
                    changed &= changed - 1;
                    let note = (word as u32 * 64 + bit) as u8;
                    if heard.keys[word] >> bit & 1 == 1 {
                        let hz = crate::sequence::hz(note as f32);
                        let velocity = (heard.velocity)(note);
                        let key = note as u16;
                        self.on(Note { key, hz, velocity }, copies, rate);
                    } else {
                        self.off(note as u16);
                    }
                }
            }
            self.keys = heard.keys;
            // Played by cables rather than keys.
            let hz = heard.ports[Output::Main as usize];
            let gate = heard.ports[Output::Gate as usize] >= 0.5 && heard.keys == [0; 2];
            if gate && (!self.signal || heard.ports[Output::Trigger as usize] >= 0.5) {
                let velocity = heard.ports[Output::Velocity as usize];
                let key = SIGNAL;
                self.on(Note { key, hz, velocity }, copies, rate);
            } else if !gate && self.signal {
                self.off(SIGNAL);
            }
            self.signal = gate;
            self.bend(SIGNAL, hz);
        }
        for (i, (voice, copy)) in self.voices.iter_mut().zip(copies).enumerate() {
            if let Some(note) = voice.waiting {
                // A voice that is taken over leaves in 3 ms.
                copy.gain -= 1.0 / (0.003 * rate);
                if copy.gain <= 0.0 {
                    copy.gain = 0.0;
                    voice.waiting = None;
                    voice.begin(note, rate, self.clock);
                }
            } else {
                copy.gain = (copy.gain + 1.0 / (0.002 * rate)).min(1.0);
            }
            voice.least = (voice.least - 1.0).max(0.0);
            if voice.key.is_none() && voice.least <= 0.0 && voice.gate {
                voice.gate = false;
                voice.released = self.clock;
            }
            let high = voice.gate && !voice.low;
            copy.gate = voice.gate || voice.waiting.is_some();
            ports[voice_output(i, 0) as usize] = voice.hz;
            ports[voice_output(i, 1) as usize] = high as u8 as f32;
            ports[voice_output(i, 2) as usize] = (high && voice.trigger) as u8 as f32;
            ports[voice_output(i, 3) as usize] = voice.velocity;
            if high {
                voice.trigger = false;
            }
            voice.low = false;
        }
        self.clock = self.clock.wrapping_add(1);
    }
    fn on(&mut self, note: Note, copies: &mut [Playing], rate: f32) {
        let count = copies.len().min(MOST);
        let clock = self.clock;
        let age = |since: u32| clock.wrapping_sub(since);
        let voices = &self.voices[..count];
        // The same key again plays its own voice again.
        let again = voices
            .iter()
            .position(|v| v.key == Some(note.key) && v.waiting.is_none() && v.gate);
        let free = || {
            (0..count)
                .filter(|i| !voices[*i].gate && voices[*i].waiting.is_none())
                .max_by_key(|i| (copies[*i].asleep, age(voices[*i].released)))
        };
        let oldest = || (0..count).max_by_key(|i| age(voices[*i].started));
        let Some(i) = again.or_else(free).or_else(oldest) else {
            return;
        };
        let (voice, copy) = (&mut self.voices[i], &mut copies[i]);
        // Whoever held it before has lost it.
        voice.key = Some(note.key);
        if copy.asleep {
            copy.asleep = false;
            copy.woken = true;
            copy.quiet = 0.0;
            copy.gain = 1.0;
            voice.begin(note, rate, clock);
        } else if again.is_some() && voice.hz == note.hz {
            voice.begin(note, rate, clock);
        } else {
            voice.started = clock;
            voice.waiting = Some(note);
        }
    }
    fn off(&mut self, key: u16) {
        for voice in &mut self.voices {
            if voice.key == Some(key) {
                voice.key = None;
            }
        }
    }
    fn bend(&mut self, key: u16, hz: f32) {
        for voice in &mut self.voices {
            if voice.key == Some(key) && voice.waiting.is_none() {
                voice.hz = hz;
            }
        }
    }
}
impl Voice {
    fn begin(&mut self, note: Note, rate: f32, clock: u32) {
        self.hz = note.hz;
        self.velocity = note.velocity;
        self.low = self.gate;
        self.gate = true;
        self.trigger = true;
        self.least = 0.003 * rate;
        self.started = clock;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        audio::Engine,
        model::Mapping,
        parser::Param,
        recipes::{assemble, audio, Wire},
    };

    const REPLACE: Mapping = Mapping::Replace;
    /// KEYBOARD → [OSC → VCA ← ADSR] → OUT, with the frame's number of voices.
    fn voice(source: &str, osc: &str, adsr: &str, voices: u8) -> (Project, Id) {
        let into =
            |from, output, to, param| -> Wire { (from, output, to, Some(param), 1.0, REPLACE) };
        let mut p = assemble(
            &[
                (source, 0.0, 0.0),
                (osc, 4.0, 0.0),
                ("VCA\nGAIN 0", 5.0, 0.0),
                (adsr, 4.0, 1.5),
                ("OUT", 8.0, 0.0),
            ],
            &[
                into(0, Output::Main, 1, Param::Frequency),
                into(0, Output::Gate, 3, Param::Gate),
                audio(1, 2),
                into(3, Output::Main, 2, Param::Amplitude),
                audio(2, 4),
            ],
        );
        let frame = p.frame_around(&[2, 3, 4].into(), "VOICE").unwrap();
        p.element_mut(frame).unwrap().group.as_mut().unwrap().voices = voices;
        (p, frame)
    }
    const ADSR: &str = "ADSR\nATTACK 5 ms\nDECAY 50 ms\nSUSTAIN 0.8\nRELEASE 100 ms";
    fn engine(p: &Project) -> Engine {
        let graph = Graph::from_project(p);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        Engine::new(&graph, 48_000.0)
    }
    fn hold(e: &Engine, notes: &[u8]) {
        let monitor = e.monitor(1).unwrap();
        monitor.hold(notes.iter().map(|n| (*n, 1.0)));
    }
    /// What OUT gets.
    fn run(e: &mut Engine, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|_| {
                e.sample_stereo(true, false);
                e.value(5).unwrap()
            })
            .collect()
    }
    fn strength(x: &[f32], hz: f32) -> f32 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos();
            let a = std::f32::consts::TAU * hz * i as f32 / 48_000.0;
            re += v * w * a.cos();
            im += v * w * a.sin();
        }
        re.hypot(im) / x.len() as f32 * 4.0
    }
    fn hz(note: u8) -> f32 {
        crate::sequence::hz(note as f32)
    }

    #[test]
    fn one_wired_voice_plays_chords() {
        let (p, _) = voice("KEYBOARD", "OSC\nAMP 0.2", ADSR, 8);
        let mut e = engine(&p);
        assert!(run(&mut e, 4800).iter().all(|x| *x == 0.0));
        hold(&e, &[60, 64, 67]);
        run(&mut e, 12_000);
        let out = run(&mut e, 24_000);
        for note in [60, 64, 67] {
            let level = strength(&out, hz(note));
            assert!((level - 0.16).abs() < 0.01, "{note}: {level}");
        }
        assert!(strength(&out, hz(62)) < 0.01);
        assert_eq!(e.copies_awake(), 3);
        // One key is lifted, another is struck: only those change.
        hold(&e, &[60, 67, 72]);
        run(&mut e, 24_000);
        let out = run(&mut e, 24_000);
        for (note, level) in [(60, 0.16), (64, 0.0), (67, 0.16), (72, 0.16)] {
            assert!((strength(&out, hz(note)) - level).abs() < 0.01, "{note}");
        }
        hold(&e, &[]);
        run(&mut e, 24_000);
        assert_eq!(e.copies_awake(), 0);
        assert!(run(&mut e, 100).iter().all(|x| *x == 0.0));
    }

    #[test]
    fn a_piano_roll_plays_chords_too() {
        let roll = "PIANO ROLL\n4 Hz\nNOTE 0 16 C4 1\nNOTE 0 16 E4 1\nNOTE 0 16 G4 1";
        let (p, _) = voice(roll, "OSC\nAMP 0.2", ADSR, 4);
        let mut e = engine(&p);
        run(&mut e, 12_000);
        let out = run(&mut e, 24_000);
        for note in [60, 64, 67] {
            assert!(strength(&out, hz(note)) > 0.1, "{note}");
        }
        assert!(strength(&out, hz(62)) < 0.01);
    }

    #[test]
    fn voices_are_limited_and_stealing_does_not_click() {
        // Sines at full sustain: the steepest they get is known.
        let (p, _) = voice(
            "KEYBOARD",
            "OSC\nAMP 0.2",
            "ADSR\nATTACK 10 ms\nSUSTAIN 1\nRELEASE 1 s",
            3,
        );
        let mut e = engine(&p);
        let mut held: Vec<u8> = vec![];
        let mut last = 0.0f32;
        for step in 0..60u8 {
            held.push(48 + (step as u32 * 7 % 24) as u8);
            held.dedup();
            if held.len() > 5 {
                held.remove(0);
            }
            hold(&e, &held);
            for x in run(&mut e, 1733) {
                // Three sines below 530 Hz and the 3 ms fades of three voices.
                let limit = 3.0 * 0.2 * (std::f32::consts::TAU * 530.0 / 48_000.0 + 1.0 / 96.0);
                assert!((x - last).abs() < limit, "{} > {limit}", (x - last).abs());
                last = x;
            }
            assert!(e.copies_awake() <= 3);
        }
        assert_eq!(e.copies_awake(), 3);
        // The latest three are the ones that sound.
        run(&mut e, 4800);
        let out = run(&mut e, 24_000);
        for note in &held[held.len() - 3..] {
            assert!(strength(&out, hz(*note)) > 0.1, "{note}");
        }
        assert!(strength(&out, hz(held[0])) < 0.02);
        // A note shorter than a fade is still heard and over soon.
        hold(&e, &[90]);
        run(&mut e, 10);
        hold(&e, &[]);
        assert!(run(&mut e, 2400).iter().any(|x| x.abs() > 0.02));
        run(&mut e, 96_000);
        assert_eq!(e.copies_awake(), 0);
    }

    #[test]
    fn copies_are_independent_but_share_what_comes_from_outside() {
        let (mut p, _) = voice("KEYBOARD", "NOISE\nAMP 0.2", "ADSR\nSUSTAIN 1", 2);
        // NOISE has no Frequency.
        p.elements.retain(|e| {
            !matches!(&e.drawing, Drawing::Arrow { to, .. } if to.parameter == Some(Param::Frequency))
        });
        let mut e = engine(&p);
        hold(&e, &[60, 64]);
        let out = run(&mut e, 48_000);
        // Two different noises add up to √2 of one, two equal ones would double.
        let rms = |x: &[f32]| (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
        let ratio = rms(&out[24_000..]) / (0.2 / 3.0f32.sqrt());
        assert!((1.3..1.55).contains(&ratio), "{ratio}");
        // A control from outside moves every copy.
        let (mut p, _) = voice("KEYBOARD", "OSC\nAMP 0", "ADSR\nSUSTAIN 1", 4);
        let dc = crate::lines::tests::boxed(&mut p, "DC\nVALUE 0.1");
        p.element_mut(dc).unwrap().translate([0.0, 5000.0]);
        crate::lines::tests::cable(&mut p, dc, 2, Some(Param::Amplitude));
        let mut e = engine(&p);
        hold(&e, &[60, 67]);
        run(&mut e, 12_000);
        let out = run(&mut e, 24_000);
        assert!((strength(&out, hz(60)) - strength(&out, hz(67))).abs() < 0.01);
        assert!(strength(&out, hz(60)) > 0.05);
    }

    #[test]
    fn a_frame_without_voices_or_notes_stays_one() {
        let (p, frame) = voice("KEYBOARD", "OSC", ADSR, 1);
        let one = Graph::from_project(&p);
        assert_eq!((one.nodes.len(), one.copies.len()), (5, 0));
        let mut free = p.clone();
        free.elements.retain(|e| e.id != frame);
        assert!(Graph::from_project(&free) == one);
        let (p, _) = voice("LFO", "OSC", ADSR, 4);
        let mut p = p;
        // An LFO has no Gate.
        p.elements.retain(|e| {
            !matches!(&e.drawing, Drawing::Arrow { to, .. } if to.parameter == Some(Param::Gate))
        });
        let g = Graph::from_project(&p);
        assert_eq!(g.warnings.len(), 1);
        assert!(g.warnings[0].contains("KEYBOARD"), "{:?}", g.warnings);
        assert_eq!(g.nodes.len(), 5);
        // Voices within voices are refused, the others play.
        let (mut p, _) = voice("KEYBOARD", "OSC", ADSR, 4);
        let inner = p.frame_around(&[2].into(), "INNER").unwrap();
        p.element_mut(inner).unwrap().group.as_mut().unwrap().voices = 2;
        p.update_frames();
        let g = Graph::from_project(&p);
        assert_eq!(g.warnings.len(), 1, "{:?}", g.warnings);
        assert!(!g.copies.is_empty());
    }

    #[test]
    fn held_notes_survive_an_edit_and_the_count_is_saved() {
        let (mut p, frame) = voice("KEYBOARD", "OSC\nAMP 0.2", ADSR, 4);
        let loaded = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, p);
        assert_eq!(
            loaded
                .element(frame)
                .unwrap()
                .group
                .as_ref()
                .unwrap()
                .voices,
            4
        );
        let mut e = engine(&p);
        hold(&e, &[60, 64]);
        let mut last = *run(&mut e, 24_000).last().unwrap();
        Param::Sustain.write(p.element_mut(4).unwrap().text_mut().unwrap(), 0.7);
        p.toggle_frame(frame);
        let mut next = engine(&p);
        next.inherit(&mut e);
        hold(&next, &[60, 64]);
        for x in run(&mut next, 4800) {
            assert!((x - last).abs() < 0.03);
            last = x;
        }
        assert_eq!(next.copies_awake(), 2);
        next.restart();
        assert_eq!(next.copies_awake(), 0);
    }

    #[test]
    fn out_inside_a_voice_and_several_outputs_work() {
        let (mut p, frame) = voice("KEYBOARD", "OSC\nAMP 0.2", ADSR, 4);
        // Everything but the keyboard goes into the frame.
        p.elements.retain(|e| e.id != frame);
        let frame = p.frame_around(&[2, 3, 4, 5].into(), "ALL").unwrap();
        p.element_mut(frame).unwrap().group.as_mut().unwrap().voices = 4;
        let mut e = engine(&p);
        hold(&e, &[60, 64, 67]);
        let mut heard = 0.0f32;
        for _ in 0..24_000 {
            heard = heard.max(e.sample_stereo(true, false)[0].abs());
        }
        assert!(heard > 0.3, "{heard}");
        hold(&e, &[]);
        run(&mut e, 24_000);
        assert_eq!(e.copies_awake(), 0);
    }
}
