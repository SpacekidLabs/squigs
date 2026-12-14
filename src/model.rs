use crate::parser::{self, Param};
use serde::{Deserialize, Serialize};

pub type Point = [f32; 2];
pub type Id = u64;
pub const INK: [u8; 3] = [205, 207, 208];
pub const CONTROL: [u8; 3] = [90, 170, 102];
pub const PARAMETER: [u8; 3] = [96, 166, 214];
pub const MINT: [u8; 3] = [150, 208, 185];
pub const LILAC: [u8; 3] = [181, 166, 229];
/// Room between a module's box and the last parameter row above it, so the row's line
/// never touches the box (the rows are 22 tall on a 25 pitch).
pub const PARAMETER_GAP: f32 = 6.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Endpoint {
    pub position: Point,
    pub attached: Option<Id>,
    #[serde(default)]
    pub output: crate::parser::Output,
    #[serde(default)]
    pub parameter: Option<Param>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Drawing {
    Rectangle {
        position: Point,
        size: Point,
        text: String,
    },
    Text {
        position: Point,
        text: String,
    },
    Arrow {
        from: Endpoint,
        to: Endpoint,
    },
    Line {
        from: Point,
        to: Point,
    },
    Freehand {
        points: Vec<Point>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mapping {
    #[default]
    Linear,
    Octaves,
    Replace,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Timing {
    #[default]
    Auto,
    Delayed,
    Immediate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub id: Id,
    pub color: [u8; 3],
    #[serde(default)]
    pub compact: bool,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub bend: f32,
    #[serde(default = "unity")]
    pub amount: f32,
    #[serde(default)]
    pub offset: f32,
    #[serde(default)]
    pub mapping: Mapping,
    #[serde(default)]
    pub timing: Timing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset: Option<crate::media::Asset>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_input: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposed: Option<Vec<Param>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameter_offsets: Vec<(Param, Point)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded_size: Option<Point>,
    #[serde(default)]
    pub conversion: crate::media::Conversion,
    /// Only for lines that are or were connected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<crate::lines::Line>,
    /// The MIDI knob that moves this control.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi: Option<crate::midi::Knob>,
    /// Makes the box a frame around others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<crate::frames::Frame>,
    /// A cable that carries both sides of what has two. Cables of older files carry
    /// their mean, as they did then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stereo: bool,
    pub drawing: Drawing,
}

fn default_font_size() -> f32 {
    28.0
}
fn unity() -> f32 {
    1.0
}

impl Element {
    pub fn module(&self) -> Option<parser::Module> {
        if self.group.is_some() {
            return None;
        }
        let text = match &self.drawing {
            Drawing::Rectangle { text, .. } => text,
            Drawing::Text { text, .. } => {
                let mut module = parser::Module::new(parser::Kind::TextFile);
                module.data = Some(crate::media::text_data(text));
                return Some(module);
            }
            _ => {
                return self
                    .line
                    .as_ref()
                    .filter(|l| self.is_line() && l.role != crate::lines::Role::Decoration)
                    .and_then(|l| parser::parse(&l.text))
                    .map(|mut m| {
                        if let Drawing::Freehand { points } = &self.drawing {
                            m.drawn = crate::drawn::Stroke::new(points).map(Into::into);
                        }
                        m
                    });
            }
        };
        let mut module = parser::parse(text).or_else(|| {
            self.asset
                .as_ref()
                .map(|_| parser::Module::new(parser::Kind::ByteFile))
        })?;
        if let Some(input) = &self.text_input {
            if module.kind == parser::Kind::Tts {
                module.speech = input.clone().into();
            }
            if matches!(module.kind, parser::Kind::TextFile | parser::Kind::TextFx) {
                module.data = Some(crate::media::text_data(input));
            }
        }
        if let Some(asset) = &self.asset {
            module.data = asset.prepared.clone();
            if matches!(module.kind, parser::Kind::Picture | parser::Kind::TextFx) {
                return Some(module);
            }
            module.kind = match module.data.as_ref().map(|d| d.data_type()) {
                Some(crate::media::DataType::Audio)
                    if matches!(
                        module.kind,
                        parser::Kind::Sampler | parser::Kind::Granular | parser::Kind::Wavetable
                    ) =>
                {
                    module.kind
                }
                Some(crate::media::DataType::Audio) => parser::Kind::AudioFile,
                Some(crate::media::DataType::Image) => parser::Kind::ImageFile,
                Some(crate::media::DataType::Text) => parser::Kind::TextFile,
                _ => parser::Kind::ByteFile,
            };
        }
        Some(module)
    }
    pub fn visible_parameters(&self, kind: parser::Kind) -> Vec<Param> {
        kind.parameters()
            .iter()
            .copied()
            .filter(|p| self.exposed.as_ref().is_none_or(|shown| shown.contains(p)))
            .collect()
    }

    pub fn text_mut(&mut self) -> Option<&mut String> {
        match &mut self.drawing {
            Drawing::Rectangle { text, .. } | Drawing::Text { text, .. } => Some(text),
            Drawing::Line { .. } | Drawing::Freehand { .. } => {
                self.line.as_mut().map(|l| &mut l.text)
            }
            _ => None,
        }
    }

    pub fn center(&self) -> Option<Point> {
        match self.drawing {
            Drawing::Rectangle { position, size, .. } => {
                Some([position[0] + size[0] / 2.0, position[1] + size[1] / 2.0])
            }
            Drawing::Text { position, .. } => Some(position),
            _ => self
                .frame()
                .map(|(p, s)| [p[0] + s[0] / 2.0, p[1] + s[1] / 2.0]),
        }
    }

    pub fn translate(&mut self, delta: Point) {
        let shift = |p: &mut Point| {
            p[0] += delta[0];
            p[1] += delta[1];
        };
        match &mut self.drawing {
            Drawing::Rectangle { position, .. } | Drawing::Text { position, .. } => shift(position),
            Drawing::Arrow { from, to } => {
                shift(&mut from.position);
                shift(&mut to.position);
            }
            Drawing::Line { from, to } => {
                shift(from);
                shift(to);
            }
            Drawing::Freehand { points } => points.iter_mut().for_each(shift),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub title: String,
    pub elements: Vec<Element>,
    pub next_id: Id,
}

impl Default for Project {
    fn default() -> Self {
        let mut p = Self::empty();
        p.title = "A little signal, a little motion".into();
        p.add(
            Drawing::Text {
                position: [110.0, 80.0],
                text: "What does a drawing sound like?".into(),
            },
            INK,
        );
        p.add(
            Drawing::Text {
                position: [113.0, 128.0],
                text: "a small experiment in sound & motion".into(),
            },
            [124, 129, 147],
        );
        let osc = p.add(
            Drawing::Rectangle {
                position: [120.0, 250.0],
                size: [170.0, 135.0],
                text: "OSC\n220 Hz\nSAW".into(),
            },
            INK,
        );
        let lpf = p.add(
            Drawing::Rectangle {
                position: [440.0, 250.0],
                size: [170.0, 135.0],
                text: "LPF\n800 Hz\nQ 0.7".into(),
            },
            INK,
        );
        let out = p.add(
            Drawing::Rectangle {
                position: [760.0, 250.0],
                size: [150.0, 135.0],
                text: "OUT".into(),
            },
            INK,
        );
        let lfo = p.add(
            Drawing::Rectangle {
                position: [440.0, 495.0],
                size: [170.0, 115.0],
                text: "LFO\n0.3 Hz\nSINE".into(),
            },
            LILAC,
        );
        for (from, to) in [(osc, lpf), (lpf, out), (lfo, lpf)] {
            let wire = p.add(
                Drawing::Arrow {
                    from: Endpoint {
                        output: crate::parser::Output::Main,
                        parameter: None,
                        position: [0.0; 2],
                        attached: Some(from),
                    },
                    to: Endpoint {
                        output: crate::parser::Output::Main,
                        parameter: None,
                        position: [0.0; 2],
                        attached: Some(to),
                    },
                },
                INK,
            );
            if from == lfo {
                p.target_parameter(wire, Param::Cutoff, 1000.0);
            }
        }
        p.add(
            Drawing::Text {
                position: [148.0, 405.0],
                text: "the voice".into(),
            },
            [124, 129, 147],
        );
        p.add(
            Drawing::Text {
                position: [645.0, 530.0],
                text: "a slow breath\nopens the filter".into(),
            },
            LILAC,
        );
        p.add(
            Drawing::Text {
                position: [117.0, 680.0],
                text: "Draw a box. Give it a name. Follow the sound.".into(),
            },
            [145, 149, 165],
        );
        p.element_mut(1).unwrap().font_size = 42.0;
        p
    }
}

fn renamed(id: &mut Id, map: &std::collections::HashMap<Id, Id>) -> bool {
    map.get(id).map(|new| *id = *new).is_some()
}

impl Project {
    pub fn instrument_board() -> Self {
        use parser::Output;
        let mut p = Self::empty();
        p.title = "Keys, notes & stereo".into();
        p.note("Keys, notes & stereo", [60., 35.], 40., INK);
        p.note("Press Play. The roll plays on the right; select KEYBOARD and play A W S E D F T G Y H U J K on the left.",[60.,95.],21.,INK);
        let keys = p.sized_module(
            "KEYBOARD\nROOT 48\nVELOCITY 0.8",
            [60., 190.],
            [490., 210.],
            &[],
        );
        let transpose = p.sized_module(
            "TRANSPOSE\nSEMITONES 12",
            [675., 230.],
            [150., 85.],
            &[Param::Semitones],
        );
        let osc = p.sized_module("OSC\nGAIN 0.2", [920., 210.], [130., 80.], &[]);
        let lpg = p.sized_module("LPG\nRELEASE 0.15", [1140., 210.], [130., 80.], &[]);
        let pan = p.sized_module("PAN\nPAN -0.7", [1360., 170.], [290., 130.], &[]);
        let roll = p.sized_module(
            "PIANO ROLL\nRATE 4\nLENGTH 16\nROOT 48",
            [60., 545.],
            [650., 370.],
            &[Param::Frequency],
        );
        let osc2 = p.sized_module("OSC\nGAIN 0.18", [825., 690.], [130., 80.], &[]);
        let lpg2 = p.sized_module("LPG\nRELEASE 0.1", [1040., 690.], [130., 80.], &[]);
        let comp = p.sized_module(
            "COMPRESSOR\nTHRESHOLD 0.15\nRATIO 3",
            [1220., 690.],
            [150., 80.],
            &[],
        );
        let pan2 = p.sized_module("PAN\nPAN 0.7", [1430., 640.], [290., 130.], &[]);
        let out = p.sized_module("OUT", [1810., 420.], [130., 100.], &[]);
        for (from, to, port, param) in [
            (keys, transpose, Output::Main, None),
            (transpose, osc, Output::Main, Some(Param::Frequency)),
            (keys, lpg, Output::Gate, Some(Param::Gate)),
            (osc, lpg, Output::Main, None),
            (lpg, pan, Output::Main, None),
            (pan, out, Output::Main, None),
            (roll, osc2, Output::Main, Some(Param::Frequency)),
            (roll, lpg2, Output::Gate, Some(Param::Gate)),
            (osc2, lpg2, Output::Main, None),
            (lpg2, comp, Output::Main, None),
            (comp, pan2, Output::Main, None),
            (pan2, out, Output::Main, None),
        ] {
            let id = p.add(
                Drawing::Arrow {
                    from: Endpoint {
                        position: [0.; 2],
                        attached: Some(from),
                        output: port,
                        parameter: None,
                    },
                    to: Endpoint {
                        position: [0.; 2],
                        attached: Some(to),
                        output: Output::Main,
                        parameter: param,
                    },
                },
                if param.is_some() { CONTROL } else { INK },
            );
            crate::graph::interpret_new_connection(&mut p, id);
        }
        p
    }

    pub fn media_board() -> Self {
        let mut p = Self::empty();
        p.title = "Anything into sound".into();
        p.add(
            Drawing::Text {
                position: [80.0, 45.0],
                text: "Text → speech. Drop an image, WAV, or any file to explore more.".into(),
            },
            PARAMETER,
        );
        let text = p.add(
            Drawing::Rectangle {
                position: [80.0, 180.0],
                size: [280.0, 180.0],
                text: "TEXT\nHello, this is Squigs. Turn your ideas into sound.".into(),
            },
            INK,
        );
        let tts = p.add(
            Drawing::Rectangle {
                position: [460.0, 220.0],
                size: [170.0, 100.0],
                text: "TTS\nLOOP 1".into(),
            },
            INK,
        );
        let out = p.add(
            Drawing::Rectangle {
                position: [770.0, 220.0],
                size: [130.0, 100.0],
                text: "OUT".into(),
            },
            INK,
        );
        for id in [text, tts, out] {
            let e = p.element_mut(id).unwrap();
            e.compact = true;
            e.exposed = Some(vec![]);
        }
        p.element_mut(tts).unwrap().exposed = Some(vec![Param::Frequency, Param::Speed]);
        for (a, b) in [(text, tts), (tts, out)] {
            let id = p.add(
                Drawing::Arrow {
                    from: Endpoint {
                        position: [0.0; 2],
                        attached: Some(a),
                        output: parser::Output::Main,
                        parameter: None,
                    },
                    to: Endpoint {
                        position: [0.0; 2],
                        attached: Some(b),
                        output: parser::Output::Main,
                        parameter: None,
                    },
                },
                INK,
            );
            crate::graph::interpret_new_connection(&mut p, id);
        }
        p.add(Drawing::Text{position:[80.0,450.0],text:"Play to hear local speech. Double-click TEXT to edit the words.\nClick a blue + to expose controls; ⌘-drag blue boxes to move them.\nDouble-click a cable to inspect its interpretation.".into()},INK);
        p
    }

    /// A working signal-flow notebook inspired by the user's planning reference.
    /// Separate clusters are audible together; each OUT is deliberately attenuated.
    pub fn planning_board() -> Self {
        let mut p = Self::empty();
        p.title = "Sound sketches".into();
        p.note("Sound sketches", [65.0, 30.0], 48.0, INK);
        p.note(
            "a notebook for signals, motion & feedback",
            [67.0, 91.0],
            24.0,
            PARAMETER,
        );
        p.note("Audio + modulation", [70.0, 180.0], 38.0, INK);
        let osc = p.module("OSC\n220 Hz\nSAW", [80.0, 320.0]);
        let filter = p.module("LPF\n800 Hz\nQ 0.7", [310.0, 320.0]);
        let out = p.module("OUT\nGAIN 0.3", [540.0, 320.0]);
        let lfo = p.module("LFO\n0.3 Hz\nSINE", [310.0, 500.0]);
        p.connect(osc, filter, 0.0);
        p.connect(filter, out, 0.0);
        let wire = p.connect(lfo, filter, 0.0);
        p.target_parameter(wire, Param::Cutoff, 650.0);
        let fm = p.module("OSC\nFREQ 70\nAMP 0.2", [80.0, 500.0]);
        p.connect(fm, out, 110.0);
        let wire = p.connect(fm, filter, -70.0);
        p.target_parameter(wire, Param::Cutoff, 1500.0);
        let wire = p.connect(lfo, filter, 65.0);
        p.target_parameter(wire, Param::Resonance, 0.4);
        let wire = p.connect(filter, fm, -110.0);
        p.target_parameter(wire, Param::Frequency, 35.0);
        p.note(
            "one output, many destinations",
            [430.0, 570.0],
            23.0,
            CONTROL,
        );
        p.note("Noise + motion", [830.0, 180.0], 38.0, INK);
        let noise = p.module("NOISE\nAMP 0.25", [840.0, 320.0]);
        let bpf = p.module("BPF\n1200 Hz\nQ 3", [1060.0, 320.0]);
        let vca = p.module("VCA\nGAIN 0", [1280.0, 320.0]);
        let clock = p.module("CLOCK\n3 Hz", [1280.0, 500.0]);
        let out = p.module("OUT\nGAIN 0.25", [1500.0, 320.0]);
        p.connect(noise, bpf, 0.0);
        p.connect(bpf, vca, 0.0);
        p.connect(vca, out, 0.0);
        let envelope = p.module("ADSR\nA 5 ms\nD 90 ms\nS 0.2\nR 80 ms", [1530.0, 590.0]);
        let wire = p.connect(clock, envelope, 0.0);
        p.target_parameter(wire, Param::Gate, 1.0);
        let wire = p.connect(envelope, vca, 70.0);
        p.target_parameter(wire, Param::Amplitude, 0.5);
        p.note("clock / gate / gain", [1000.0, 590.0], 24.0, CONTROL);
        p.note("Feedback study", [70.0, 710.0], 38.0, INK);
        let osc = p.module("OSC\n110 Hz\nSINE", [80.0, 850.0]);
        let delay = p.module("DELAY\nTIME 120 ms\nMIX 0.65", [310.0, 850.0]);
        let lpf = p.module("LPF\n1700 Hz\nQ 0.7", [540.0, 850.0]);
        let out = p.module("OUT\nGAIN 0.25", [770.0, 850.0]);
        p.connect(osc, delay, 0.0);
        p.connect(delay, lpf, 0.0);
        p.connect(lpf, out, 0.0);
        let back = p.connect(lpf, delay, -170.0);
        p.element_mut(back).unwrap().amount = 0.65;
        p.note(
            "return through the filter",
            [320.0, 1040.0],
            24.0,
            [219, 134, 130],
        );
        p.note(
            "double-click the return to change its amount",
            [195.0, 1090.0],
            22.0,
            [145, 145, 145],
        );
        p.note("Stepped movement", [1060.0, 710.0], 38.0, INK);
        let random = p.module("NOISE\nAMP 0.9", [1060.0, 850.0]);
        let hold = p.module("HOLD\nRATE 4 Hz", [1280.0, 850.0]);
        let slew = p.module("SLEW\nTIME 120 ms", [1500.0, 850.0]);
        p.connect(random, hold, 0.0);
        p.connect(hold, slew, 0.0);
        let wire = p.connect(slew, bpf, 140.0);
        p.target_parameter(wire, Param::Cutoff, 800.0);
        p.note(
            "smooth the jumps, then move the cutoff",
            [1090.0, 1010.0],
            24.0,
            CONTROL,
        );
        p.note(
            "White: signal      Green dashes: parameter input      Blue: parameters",
            [70.0, 1250.0],
            25.0,
            INK,
        );
        p.note(
            "Draw any loop. Add a delay for time, a filter for tone, a VCA for movement.",
            [70.0, 1300.0],
            25.0,
            [145, 145, 145],
        );
        p
    }
    pub fn sequencing_board() -> Self {
        use crate::parser::{Output, Param};
        let mut p = Self::empty();
        p.title = "Sequence sketches".into();
        p.note("Sequence sketches", [65.0, 20.0], 48.0, INK);
        p.note(
            "Drag blue values. Paint steps. Draw a curve. Patch time itself.",
            [67.0, 90.0],
            25.0,
            PARAMETER,
        );
        let mut add = |text: &str, position: Point, size: Point| {
            let id = p.module(text, position);
            if let Some(Element {
                drawing: Drawing::Rectangle { size: s, .. },
                ..
            }) = p.element_mut(id)
            {
                *s = size;
            }
            id
        };
        let clock = add("CLOCK\nBPM 120", [70.0, 330.0], [150.0, 96.0]);
        let steps=add("STEPS\nMODE NOTES\nVALUES C3 E3 G3 B3 A3 G3 E3 D3\nGATES 1 1 1 0 1 1 1 1\nRATCHETS 1 1 2 1 1 2 1 1",[340.0,420.0],[360.0,170.0]);
        let env = add(
            "ADSR\nA 5 ms\nD 150 ms\nS 0.3\nR 100 ms",
            [800.0, 420.0],
            [150.0, 96.0],
        );
        let curve = add(
            "CURVE\nFREQ 0.5\nPOINTS 0 0.2 0.9 0.4 -0.6 -0.2 0.5 0.1",
            [1060.0, 390.0],
            [300.0, 150.0],
        );
        let osc = add("OSC\nFREQ 0\nSAW\nAMP 0.2", [800.0, 740.0], [150.0, 70.0]);
        let vca = add("VCA\nGAIN 0", [1060.0, 740.0], [150.0, 70.0]);
        let filter = add("LPF\nCUTOFF 1800\nQ 1.2", [1320.0, 740.0], [150.0, 70.0]);
        let out = add("OUT\nGAIN 0.6", [1570.0, 740.0], [130.0, 70.0]);
        let divider = add("DIVIDER\nRATIO 4", [340.0, 900.0], [150.0, 96.0]);
        let scope = add("SCOPE", [1320.0, 1010.0], [330.0, 150.0]);
        let wire = p.connect(clock, steps, 0.0);
        p.target_parameter(wire, Param::ClockInput, 1.0);
        let wire = p.connect(steps, osc, 0.0);
        p.target_parameter(wire, Param::Frequency, 1.0);
        p.element_mut(wire).unwrap().mapping = Mapping::Replace;
        let wire = p.connect(steps, env, 0.0);
        p.target_parameter(wire, Param::Gate, 1.0);
        if let Drawing::Arrow { from, .. } = &mut p.element_mut(wire).unwrap().drawing {
            from.output = Output::Gate;
        }
        let wire = p.connect(env, vca, 0.0);
        p.target_parameter(wire, Param::Amplitude, 1.0);
        p.connect(osc, vca, 0.0);
        p.connect(vca, filter, 0.0);
        p.connect(filter, out, 0.0);
        p.connect(filter, scope, 65.0);
        let wire = p.connect(curve, filter, 40.0);
        p.target_parameter(wire, Param::Cutoff, 1500.0);
        p.connect(clock, divider, 40.0);
        let wire = p.connect(divider, curve, 70.0);
        p.target_parameter(wire, Param::Reset, 1.0);
        p.note(
            "one clock, independent outputs",
            [340.0, 640.0],
            24.0,
            CONTROL,
        );
        p.note(
            "four beats / redraw the movement",
            [510.0, 920.0],
            24.0,
            CONTROL,
        );
        p.note(
            "STEPS: drag bars / Alt-click rests / double-click notes",
            [70.0, 1170.0],
            24.0,
            PARAMETER,
        );
        p.note(
            "Blue boxes: drag to scrub / Shift = fine / double-click to type",
            [70.0, 1220.0],
            24.0,
            PARAMETER,
        );
        p
    }
    pub(crate) fn note(&mut self, text: &str, position: Point, size: f32, color: [u8; 3]) {
        let id = self.add(
            Drawing::Text {
                position,
                text: text.into(),
            },
            color,
        );
        self.element_mut(id).unwrap().font_size = size;
    }
    fn sized_module(&mut self, text: &str, position: Point, size: Point, exposed: &[Param]) -> Id {
        let id = self.add(
            Drawing::Rectangle {
                position,
                size,
                text: text.into(),
            },
            INK,
        );
        let e = self.element_mut(id).unwrap();
        e.compact = true;
        e.exposed = Some(exposed.to_vec());
        id
    }
    fn module(&mut self, text: &str, position: Point) -> Id {
        let id = self.add(
            Drawing::Rectangle {
                position,
                size: [134.0, 62.0],
                text: text.into(),
            },
            INK,
        );
        self.element_mut(id).unwrap().compact = true;
        id
    }
    fn connect(&mut self, a: Id, b: Id, bend: f32) -> Id {
        let id = self.add(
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
        self.element_mut(id).unwrap().bend = bend;
        id
    }

    pub fn empty() -> Self {
        Self {
            version: 2,
            title: "Untitled sketch".into(),
            elements: vec![],
            next_id: 1,
        }
    }
    pub fn add(&mut self, drawing: Drawing, color: [u8; 3]) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        self.elements.push(Element {
            id,
            color,
            compact: false,
            font_size: default_font_size(),
            bend: 0.0,
            amount: 1.0,
            offset: 0.0,
            mapping: Mapping::Linear,
            timing: Timing::Auto,
            asset: None,
            text_input: None,
            exposed: None,
            parameter_offsets: vec![],
            expanded_size: None,
            conversion: crate::media::Conversion::Direct,
            line: None,
            midi: None,
            group: None,
            stereo: false,
            drawing,
        });
        id
    }
    /// Adds everything in `other`, moved by `delta`, under fresh IDs. Cables inside it
    /// stay connected; nothing already here changes. Returns the new IDs.
    pub fn merge(&mut self, mut other: Project, delta: Point) -> Vec<Id> {
        let map: std::collections::HashMap<_, _> = other
            .elements
            .iter()
            .map(|e| {
                let id = self.next_id;
                self.next_id += 1;
                (e.id, id)
            })
            .collect();
        for e in &mut other.elements {
            e.id = map[&e.id];
            e.translate(delta);
            if let Some(group) = &mut e.group {
                group.members.retain_mut(|id| renamed(id, &map));
                group.ports.retain_mut(|port| renamed(&mut port.id, &map));
            }
            if let Drawing::Arrow { from, to } = &mut e.drawing {
                from.attached = from.attached.and_then(|id| map.get(&id).copied());
                to.attached = to.attached.and_then(|id| map.get(&id).copied());
            }
        }
        let ids = other.elements.iter().map(|e| e.id).collect();
        self.elements.extend(other.elements);
        ids
    }
    pub fn element(&self, id: Id) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
    pub fn element_mut(&mut self, id: Id) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }
    pub fn target_parameter(&mut self, wire: Id, parameter: Param, amount: f32) {
        if let Some(e) = self.element_mut(wire) {
            if let Drawing::Arrow { to, .. } = &mut e.drawing {
                to.parameter = Some(parameter);
            }
            e.amount = amount;
        }
    }
    /// World-space chip bounds shared by rendering, hit testing and attachment geometry.
    pub fn parameter_bounds(&self, id: Id, parameter: Param) -> Option<(Point, Point)> {
        let e = self.element(id)?;
        if self.hidden_by(id).is_some() {
            return self.port_chip(id, parameter);
        }
        let (position, size) = e.frame()?;
        let m = e.module()?;
        let params = e.visible_parameters(m.kind);
        let offset = e
            .parameter_offsets
            .iter()
            .find(|(p, _)| *p == parameter)
            .map(|(_, p)| *p)
            .unwrap_or([0.0; 2]);
        let index = params.iter().position(|p| *p == parameter)?;
        Some((
            [
                position[0] + size[0] / 2.0 - 84.0 + offset[0],
                position[1] + 3.0 - PARAMETER_GAP - (params.len() - index) as f32 * 25.0
                    + offset[1],
            ],
            [168.0, 22.0],
        ))
    }
    pub fn ghost_parameter_bounds(&self, id: Id, parameter: Param) -> Option<(Point, Point)> {
        if let Some(bounds) = self.parameter_bounds(id, parameter) {
            return Some(bounds);
        }
        let e = self.element(id)?;
        if self.hidden_by(id).is_some() {
            return None;
        }
        let module = e.module()?;
        let (position, size) = e.frame()?;
        let shown = e.visible_parameters(module.kind);
        let hidden: Vec<_> = module
            .kind
            .parameters()
            .iter()
            .filter(|p| !shown.contains(p))
            .collect();
        let index = hidden.iter().position(|p| **p == parameter)?;
        let offset = e
            .parameter_offsets
            .iter()
            .find(|(p, _)| *p == parameter)
            .map(|(_, p)| *p)
            .unwrap_or([0.0; 2]);
        Some((
            [
                position[0] + size[0] / 2.0 - 84.0 + offset[0],
                position[1] + 3.0 - PARAMETER_GAP - (shown.len() + index + 1) as f32 * 25.0
                    + offset[1],
            ],
            [168.0, 22.0],
        ))
    }
    pub fn endpoint_center(&self, endpoint: &Endpoint) -> Point {
        if let Some((position, size)) = endpoint
            .attached
            .zip(endpoint.parameter)
            .and_then(|(id, param)| self.parameter_bounds(id, param))
        {
            return [position[0] + size[0] / 2.0, position[1] + size[1] / 2.0];
        }
        if let Some(at) = self.body_port(endpoint) {
            return at;
        }
        endpoint
            .attached
            .and_then(|id| self.element(id))
            .and_then(Element::center)
            .unwrap_or(endpoint.position)
    }
    pub fn arrow_points(&self, from: &Endpoint, to: &Endpoint) -> (Point, Point) {
        if from.attached.is_some() && from.attached == to.attached && to.parameter.is_none() {
            if let Some((position, size)) = from
                .attached
                .and_then(|id| self.element(id))
                .and_then(Element::frame)
            {
                return (
                    from.attached
                        .and_then(|id| self.output_position(id, from.output))
                        .unwrap_or([position[0] + size[0], position[1] + size[1] / 2.0]),
                    [position[0] + size[0] / 2.0, position[1]],
                );
            }
        }
        let a = self.endpoint_center(from);
        let b = self.endpoint_center(to);
        (self.output_point(from, b), self.boundary(to, a))
    }
    pub fn curved_arrow_points(&self, from: &Endpoint, to: &Endpoint, bend: f32) -> (Point, Point) {
        if bend.abs() < 4.0 || (from.attached.is_some() && from.attached == to.attached) {
            return self.arrow_points(from, to);
        }
        let a = self.endpoint_center(from);
        let b = self.endpoint_center(to);
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy).max(0.001);
        let toward = [
            (a[0] + b[0]) * 0.5 - dy / len * bend,
            (a[1] + b[1]) * 0.5 + dx / len * bend,
        ];
        (self.output_point(from, toward), self.boundary(to, toward))
    }
    pub fn output_position(&self, id: Id, output: crate::parser::Output) -> Option<Point> {
        if self.hidden_by(id).is_some() {
            return self.port_position(id, crate::frames::Side::Output(output));
        }
        let (position, size) = self.element(id)?.frame()?;
        let module = self.element(id)?.module()?;
        let outputs = module.outputs();
        let i = outputs.iter().position(|p| *p == output)?;
        if module.kind == crate::parser::Kind::Steps {
            use crate::parser::Output;
            let first_height = module.step_first_height(size[1]);
            let y = if output == Output::Main {
                34.0 + first_height * 0.5
            } else if output as usize >= Output::Row2 as usize {
                34.0 + first_height
                    + 8.0
                    + 16.0
                    + (output as usize - Output::Row2 as usize) as f32 * 40.0
            } else {
                // Shared timing outputs live in their own footer, away from row outputs.
                let column = match output {
                    Output::Gate => 0,
                    Output::Trigger => 1,
                    Output::Phase => 2,
                    _ => 3,
                };
                return Some([
                    position[0] + size[0] * (column + 1) as f32 / 4.0 - 12.0,
                    position[1] + size[1] - 38.0,
                ]);
            };
            return Some([position[0] + size[0], position[1] + y]);
        }
        if module.kind == crate::parser::Kind::PianoRoll {
            if let Some((voice, port)) = output.voice() {
                return Some([
                    position[0] + 12.0 + (size[0] - 89.0) * (voice + 1) as f32 / 8.0 - 8.0,
                    position[1] + size[1] - 104.0 + port as f32 * 22.0,
                ]);
            }
            return Some([
                position[0] + size[0],
                position[1] + size[1] * (i + 1) as f32 / 8.0,
            ]);
        }
        Some([
            position[0] + size[0],
            position[1] + size[1] * (i + 1) as f32 / (outputs.len() + 1) as f32,
        ])
    }
    fn output_point(&self, endpoint: &Endpoint, toward: Point) -> Point {
        endpoint
            .attached
            .and_then(|id| self.output_position(id, endpoint.output))
            .unwrap_or_else(|| self.boundary(endpoint, toward))
    }
    fn body_port(&self, endpoint: &Endpoint) -> Option<Point> {
        self.port_position(endpoint.attached?, crate::frames::Side::Body)
    }
    fn boundary(&self, endpoint: &Endpoint, toward: Point) -> Point {
        if let Some((position, size)) = endpoint
            .attached
            .zip(endpoint.parameter)
            .and_then(|(id, param)| self.parameter_bounds(id, param))
        {
            return [position[0], position[1] + size[1] / 2.0];
        }
        if let Some(at) = self.body_port(endpoint) {
            return at;
        }
        if let Some((position, size)) = endpoint
            .attached
            .and_then(|id| self.element(id))
            .and_then(Element::frame)
        {
            let c = [position[0] + size[0] / 2.0, position[1] + size[1] / 2.0];
            let d = [toward[0] - c[0], toward[1] - c[1]];
            let scale = (d[0].abs() / (size[0] / 2.0)).max(d[1].abs() / (size[1] / 2.0));
            if scale > 0.001 {
                return [c[0] + d[0] / scale, c[1] + d[1] / scale];
            }
            return c;
        }
        endpoint.position
    }
}
