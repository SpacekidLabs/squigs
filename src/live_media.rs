//! Bounded live media. Frames are prepared off the audio thread, then transformed
//! incrementally (at most 16 cells per sample). No allocation, locks, or decoding
//! occur during playback. Audio readers and the canvas consume committed frames.
use crate::{
    media::{Content, Prepared},
    parser::{Kind, Module, Output, OUTPUTS},
};

pub const SIDE: usize = 64;
pub const CELLS: usize = SIDE * SIDE;
pub const TEXT_LIMIT: usize = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub image: bool,
    pub width: usize,
    pub height: usize,
    pub len: usize,
    // Packed RGB for pictures; Unicode scalar values for text.
    pub cells: [u32; CELLS],
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            image: false,
            width: 0,
            height: 0,
            len: 0,
            cells: [0; CELLS],
        }
    }
}
fn finite(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}
fn pack(rgb: [f32; 3]) -> u32 {
    let c = rgb.map(|v| (finite(v, 0.0).clamp(0.0, 1.0) * 255.0).round() as u32);
    (c[0] << 16) | (c[1] << 8) | c[2]
}
pub fn rgb(c: u32) -> [u8; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}
fn light(c: [f32; 3]) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
impl Frame {
    pub fn from_module(m: &Module) -> Option<Box<Self>> {
        let mut f = Box::new(Self::default());
        if let Some(data) = &m.data {
            if !f.load(data) && !is_live(m.kind) {
                return None;
            }
        } else if !is_live(m.kind) {
            return None;
        }
        if f.len == 0 && m.kind == Kind::Picture {
            f.image = true;
            f.width = SIDE;
            f.height = SIDE;
            f.len = CELLS;
            for y in 0..SIDE {
                for x in 0..SIDE {
                    f.cells[y * SIDE + x] = pack([
                        x as f32 / 63.0,
                        y as f32 / 63.0,
                        ((x / 8 + y / 8) % 2) as f32,
                    ]);
                }
            }
        }
        if m.kind == Kind::Picture && !f.image {
            let source = f.clone();
            f.dimensions(true, CELLS);
            for i in 0..f.len {
                f.cells[i] = pack(source.pixel(
                    (i % SIDE) as f32 / SIDE as f32,
                    (i / SIDE) as f32 / SIDE as f32,
                ));
            }
        } else if m.kind == Kind::TextFx && f.image {
            let source = f.clone();
            f.dimensions(false, TEXT_LIMIT);
            for i in 0..f.len {
                f.cells[i] = source.character(i);
            }
        }
        Some(f)
    }
    fn load(&mut self, data: &Prepared) -> bool {
        match &data.content {
            Content::Image { width, height, .. } => {
                let scale = SIDE as f32 / (*width).max(*height).max(1) as f32;
                self.image = true;
                self.width = ((*width as f32 * scale).round() as usize).clamp(1, SIDE);
                self.height = ((*height as f32 * scale).round() as usize).clamp(1, SIDE);
                self.len = self.width * self.height;
                for y in 0..self.height {
                    for x in 0..self.width {
                        let v = data.values(
                            (x as f32 + 0.5) / self.width as f32,
                            (y as f32 + 0.5) / self.height as f32,
                        );
                        self.cells[y * self.width + x] = pack([v[1], v[2], v[3]]);
                    }
                }
            }
            Content::Text { codes, .. } => {
                self.dimensions(false, codes.len().min(TEXT_LIMIT));
                self.cells[..self.len].copy_from_slice(&codes[..self.len]);
            }
            _ => return false,
        }
        true
    }
    fn dimensions(&mut self, image: bool, len: usize) {
        self.image = image;
        self.len = len;
        self.width = if image { SIDE } else { 0 };
        self.height = if image { SIDE } else { 0 };
    }
    pub fn text(&self) -> String {
        self.cells[..self.len]
            .iter()
            .filter_map(|&c| char::from_u32(c))
            .collect()
    }
    fn pixel(&self, x: f32, y: f32) -> [f32; 3] {
        if self.len == 0 {
            return [0.0; 3];
        }
        let x = finite(x, 0.0).rem_euclid(1.0);
        let y = finite(y, 0.0).rem_euclid(1.0);
        if self.image {
            let col = (x * self.width as f32) as usize % self.width;
            let row = (y * self.height as f32) as usize % self.height;
            rgb(self.cells[row * self.width + col]).map(|v| v as f32 / 255.0)
        } else {
            // Text -> colored bit pattern: each row reads a character, each
            // column a bit. The mapping is deterministic and reversible in spirit.
            let c = self.cells[(y * self.len as f32) as usize % self.len];
            let bit = (c >> ((x * 21.0) as u32).min(20)) & 1;
            [bit as f32, (c % 127) as f32 / 126.0, (1 - bit) as f32]
        }
    }
    fn character(&self, index: usize) -> u32 {
        if self.len == 0 {
            return 32;
        }
        if self.image {
            const RAMP: &[u8] = b" .:-=+*#%@";
            let c = self.pixel((index % 16) as f32 / 16.0, (index / 16 % 16) as f32 / 16.0);
            RAMP[(light(c) * 9.0).round().clamp(0.0, 9.0) as usize] as u32
        } else {
            self.cells[index % self.len]
        }
    }
    pub fn values(&self, position: f32, y: f32, gain: f32) -> [f32; OUTPUTS] {
        let mut out = [0.0; OUTPUTS];
        let pos = finite(position, 0.0).clamp(0.0, 1.0);
        if self.image {
            let c = self.pixel(pos.min(0.999999), finite(y, 0.5).clamp(0.0, 0.999999));
            out[0] = light(c) * gain;
            out[Output::Red as usize] = c[0] * gain;
            out[Output::Green as usize] = c[1] * gain;
            out[Output::Blue as usize] = c[2] * gain;
        } else if self.len != 0 {
            let code = self.cells[((pos * self.len as f32) as usize).min(self.len - 1)] as f32;
            out[0] = (code / 127.0).clamp(0.0, 1.0) * gain;
            out[Output::Raw as usize] = code;
        }
        out[Output::Phase as usize] = pos;
        out
    }
}
pub fn is_live(kind: Kind) -> bool {
    matches!(kind, Kind::Picture | Kind::TextFx)
}

#[derive(Clone, Copy, Default)]
struct Settings {
    sx: f32,
    sy: f32,
    sin: f32,
    cos: f32,
    brightness: f32,
    contrast: f32,
    shift: i32,
    scroll: i32,
    scramble: f32,
    feedback: f32,
}
pub struct Live {
    pub work: Box<Frame>,
    source: Box<Frame>,
    settings: Settings,
    cursor: usize,
    remaining: usize,
    chunk: usize,
    generation: u32,
    phase: f32,
    reset_high: bool,
    pub restart: bool,
}
impl Live {
    pub fn new(seed: &Frame) -> Self {
        Self {
            work: Box::new(seed.clone()),
            source: Box::new(seed.clone()),
            settings: Settings::default(),
            cursor: 0,
            remaining: 0,
            chunk: 1,
            generation: 0,
            phase: 0.0,
            reset_high: false,
            restart: false,
        }
    }
    pub fn reset(&mut self, seed: &Frame) {
        self.work.as_mut().clone_from(seed);
        self.source.as_mut().clone_from(seed);
        self.settings = Settings::default();
        self.cursor = 0;
        self.remaining = 0;
        self.chunk = 1;
        self.generation = 0;
        self.phase = 0.0;
        self.reset_high = false;
        self.restart = false;
    }
    /// Returns true only when a whole frame is ready. `current` remains immutable
    /// until then, including for self-feedback. Parameters and input are latched.
    pub fn process(
        &mut self,
        current: &Frame,
        input: &Frame,
        seed: &Frame,
        m: &Module,
        rate: f32,
        playing: bool,
    ) -> bool {
        let edge = m.reset >= 0.5 && !self.reset_high;
        self.reset_high = m.reset >= 0.5;
        if self.restart || edge {
            self.work.as_mut().clone_from(seed);
            self.remaining = 0;
            self.generation = 0;
            self.phase = 0.0;
            self.restart = false;
            return true;
        }
        if !playing || m.freeze >= 0.5 {
            return false;
        }
        self.phase = (self.phase + finite(m.speed, 0.0).clamp(-16.0, 16.0) / rate).rem_euclid(1.0);
        if self.remaining == 0 {
            self.source.as_mut().clone_from(input);
            let angle = finite(m.rotate, 0.0).rem_euclid(360.0).to_radians();
            self.settings = Settings {
                sx: finite(m.shift_x, 0.0).rem_euclid(1.0),
                sy: finite(m.shift_y, 0.0).rem_euclid(1.0),
                sin: angle.sin(),
                cos: angle.cos(),
                brightness: finite(m.brightness, 0.0).clamp(-1.0, 1.0),
                contrast: finite(m.contrast, 1.0).clamp(0.0, 4.0),
                shift: finite(m.char_shift, 0.0).clamp(-95.0, 95.0).round() as i32,
                scroll: finite(m.scroll, 0.0).clamp(-256.0, 256.0).round() as i32,
                scramble: finite(m.scramble, 0.0).clamp(0.0, 1.0),
                feedback: finite(m.feedback, 0.0).clamp(0.0, 1.0),
            };
            if m.kind == Kind::Picture {
                if input.image {
                    self.work.width = input.width;
                    self.work.height = input.height;
                    self.work.len = input.len;
                    self.work.image = true;
                } else {
                    self.work.dimensions(true, CELLS);
                }
            } else {
                self.work
                    .dimensions(false, if input.image { TEXT_LIMIT } else { input.len });
            }
            self.remaining = (rate / finite(m.frame_rate, 12.0).clamp(0.25, 30.0))
                .ceil()
                .max(1.0) as usize;
            self.remaining = self.remaining.max(self.work.len.div_ceil(16));
            self.chunk = self.work.len.div_ceil(self.remaining).max(1);
            self.cursor = 0;
            self.generation = self.generation.wrapping_add(1);
        }
        let s = self.settings;
        for i in self.cursor..(self.cursor + self.chunk).min(self.work.len) {
            let random = hash(i as u32 ^ self.generation.wrapping_mul(0x9e3779b9));
            if self.work.image {
                let x = (i % self.work.width) as f32 / self.work.width as f32 - 0.5;
                let y = (i / self.work.width) as f32 / self.work.height as f32 - 0.5;
                let u = x * s.cos - y * s.sin + 0.5 - s.sx;
                let v = x * s.sin + y * s.cos + 0.5 - s.sy;
                let original = self.source.pixel(u, v);
                let previous = current.pixel(u, v);
                self.work.cells[i] = pack(std::array::from_fn(|c| {
                    let blended = original[c] * (1.0 - s.feedback) + previous[c] * s.feedback;
                    (blended - 0.5) * s.contrast + 0.5 + s.brightness
                }));
            } else {
                let n = self.work.len.max(1);
                let scrambled = random as f32 / (u32::MAX as f32) < s.scramble;
                let at = if scrambled {
                    random as usize % n
                } else {
                    (i as i32 - s.scroll).rem_euclid(n as i32) as usize
                };
                let feedback = hash(random ^ 0xa511e9b3) as f32 / (u32::MAX as f32) < s.feedback;
                let c = if feedback {
                    current.character(at)
                } else {
                    self.source.character(at)
                };
                self.work.cells[i] = if s.shift == 0 || c < 32 {
                    c
                } else if c <= 126 {
                    ((c as i32 - 32 + s.shift).rem_euclid(95) + 32) as u32
                } else {
                    // Shift Unicode scalars while skipping the surrogate range.
                    let scalar = if c >= 0xe000 { c - 0x800 } else { c };
                    let next = (scalar as i32 + s.shift).rem_euclid(0x110000 - 0x800) as u32;
                    if next >= 0xd800 {
                        next + 0x800
                    } else {
                        next
                    }
                };
            }
        }
        self.cursor = (self.cursor + self.chunk).min(self.work.len);
        self.remaining -= 1;
        self.remaining == 0
    }
    pub fn position(&self, m: &Module, addressed: bool) -> f32 {
        if addressed {
            finite(m.position, 0.0).clamp(0.0, 1.0)
        } else {
            (finite(m.position, 0.0) + self.phase).rem_euclid(1.0)
        }
    }
}
fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

pub fn demo_project() -> crate::model::Project {
    use crate::model::{Drawing, Endpoint, Mapping, Project, INK, LILAC, MINT};
    use crate::parser::Param;
    let mut p = Project::empty();
    p.title = "Pictures, words & feedback".into();
    p.add(
        Drawing::Text {
            position: [70.0, 40.0],
            text: "Pictures, words & feedback".into(),
        },
        MINT,
    );
    p.add(Drawing::Text { position: [70.0, 90.0], text: "Press Play. The picture changes the pitch; the sound brightens the picture.\nWords mutate and turn the picture. Freeze holds a medium; Restart restores the seeds.".into() }, INK);
    let mut node = |text: &str, position, size, controls: Vec<Param>| {
        let id = p.add(
            Drawing::Rectangle {
                position,
                size,
                text: text.into(),
            },
            INK,
        );
        p.element_mut(id).unwrap().exposed = Some(controls);
        id
    };
    let picture = node("PICTURE\nFRAMERATE 12\nFEEDBACK 0.75\nROTATE 2\nSHIFTX 0.015\nBRIGHTNESS -0.035\nSPEED 0.21", [70.0, 320.0], [330.0, 310.0], vec![Param::Feedback, Param::Freeze, Param::FrameRate]);
    let text = node("TEXT FX\npictures become sound / words bend light /\nFRAMERATE 4\nCHARSHIFT 1\nSCROLL 1\nFEEDBACK 0.8\nSPEED 0.13", [580.0, 320.0], [360.0, 240.0], vec![Param::CharShift, Param::Feedback, Param::Freeze]);
    let ascii = node(
        "TEXT FX\nFRAMERATE 8\nSPEED 0.2",
        [1100.0, 320.0],
        [330.0, 300.0],
        vec![Param::Freeze],
    );
    let pattern = node(
        "PICTURE\nFRAMERATE 8\nFEEDBACK 0.4\nROTATE 3",
        [1100.0, 800.0],
        [330.0, 270.0],
        vec![Param::Feedback],
    );
    let osc = node(
        "OSC\nFREQ 220\nGAIN 0.12\nSINE",
        [70.0, 820.0],
        [160.0, 100.0],
        vec![Param::Frequency],
    );
    let follower = node(
        "FOLLOWER\nATTACK 30 ms\nRELEASE 180 ms\nGAIN 1",
        [370.0, 820.0],
        [170.0, 100.0],
        vec![],
    );
    let out = node("OUT\nGAIN 0.7", [720.0, 820.0], [150.0, 100.0], vec![]);
    for (from, port, to, param, amount, offset, media) in [
        (
            picture,
            Output::Main,
            osc,
            Some(Param::Frequency),
            660.0,
            110.0,
            false,
        ),
        (osc, Output::Main, out, None, 1.0, 0.0, false),
        (osc, Output::Main, follower, None, 1.0, 0.0, false),
        (
            follower,
            Output::Main,
            picture,
            Some(Param::Brightness),
            0.8,
            -0.035,
            false,
        ),
        (
            text,
            Output::Main,
            picture,
            Some(Param::Rotate),
            12.0,
            -4.0,
            false,
        ),
        (
            picture,
            Output::Blue,
            text,
            Some(Param::Scramble),
            0.35,
            0.0,
            false,
        ),
        (picture, Output::Main, ascii, None, 1.0, 0.0, true),
        (ascii, Output::Main, pattern, None, 1.0, 0.0, true),
        (
            pattern,
            Output::Red,
            text,
            Some(Param::FrameRate),
            4.0,
            1.0,
            false,
        ),
    ] {
        let id = p.add(
            Drawing::Arrow {
                from: Endpoint {
                    position: [0.0; 2],
                    attached: Some(from),
                    parameter: None,
                    output: port,
                },
                to: Endpoint {
                    position: [0.0; 2],
                    attached: Some(to),
                    parameter: param,
                    output: Output::Main,
                },
            },
            if media { LILAC } else { INK },
        );
        let e = p.element_mut(id).unwrap();
        e.amount = amount;
        e.offset = offset;
        e.mapping = if param.is_some() {
            Mapping::Replace
        } else {
            Mapping::Linear
        };
        if media {
            e.conversion = crate::media::Conversion::Media;
            e.bend = if from == picture { -400.0 } else { -100.0 };
        }
        if from == osc && to == out {
            e.bend = 170.0;
        }
    }
    for (position, text) in [
        ([70.0, 660.0], "Light to sound and back"),
        (
            [580.0, 600.0],
            "Characters turn the picture; blue scrambles the words",
        ),
        ([1100.0, 660.0], "Picture to text to colored pattern"),
    ] {
        p.add(
            Drawing::Text {
                position,
                text: text.into(),
            },
            LILAC,
        );
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    fn advance(live: &mut Live, current: &mut Box<Frame>, seed: &Frame, m: &Module, n: usize) {
        for _ in 0..n {
            if live.process(current, seed, seed, m, 1000.0, true) {
                std::mem::swap(current, &mut live.work);
            }
        }
    }
    #[test]
    fn text_feedback_freeze_reset_and_visible_values_agree() {
        let mut m =
            crate::parser::parse("TEXT FX\nABC\nFRAMERATE 10\nCHARSHIFT 1\nFEEDBACK 1\nSPEED 0")
                .unwrap();
        let seed = Frame::from_module(&m).unwrap();
        let mut current = seed.clone();
        let mut live = Live::new(&seed);
        advance(&mut live, &mut current, &seed, &m, 99);
        assert_eq!(current.text(), "ABC", "partial frames must not escape");
        advance(&mut live, &mut current, &seed, &m, 1);
        assert_eq!(current.text(), "BCD");
        advance(&mut live, &mut current, &seed, &m, 100);
        assert_eq!(current.text(), "CDE");
        assert_eq!(
            current.values(0.0, 0.0, 1.0)[Output::Raw as usize],
            'C' as u32 as f32
        );
        m.freeze = 1.0;
        advance(&mut live, &mut current, &seed, &m, 500);
        assert_eq!(current.text(), "CDE");
        m.reset = 1.0;
        advance(&mut live, &mut current, &seed, &m, 1);
        assert_eq!(current.text(), "ABC", "reset works even while frozen");
        m.freeze = 0.0;
        advance(&mut live, &mut current, &seed, &m, 100);
        assert_eq!(current.text(), "BCD", "held reset only triggers once");
    }
    #[test]
    fn picture_feedback_is_bounded_and_changes_the_sampled_pixels() {
        let mut m = Module::new(Kind::Picture);
        m.frame_rate = 10.0;
        m.brightness = 0.1;
        m.feedback = 1.0;
        let seed = Frame::from_module(&m).unwrap();
        let mut current = seed.clone();
        let mut live = Live::new(&seed);
        // Low artificial sample rates lengthen the frame to honor the 16-cell budget.
        advance(&mut live, &mut current, &seed, &m, 256);
        assert!(current.values(0.0, 0.0, 1.0)[0] > seed.values(0.0, 0.0, 1.0)[0]);
        advance(&mut live, &mut current, &seed, &m, 256 * 20);
        assert_eq!(current.cells[0], 0xffffff);
        m.brightness = f32::NAN;
        m.rotate = f32::INFINITY;
        m.shift_x = f32::NAN;
        advance(&mut live, &mut current, &seed, &m, 256);
        assert!(current
            .values(f32::NAN, f32::NAN, 1.0)
            .iter()
            .all(|v| v.is_finite()));
    }
    #[test]
    fn whole_media_conversion_latches_input_and_preserves_unicode() {
        let m = crate::parser::parse("TEXT FX\n🦑é中\nFRAMERATE 10\nSPEED 0").unwrap();
        let seed = Frame::from_module(&m).unwrap();
        let mut current = seed.clone();
        let mut live = Live::new(&seed);
        advance(&mut live, &mut current, &seed, &m, 100);
        assert_eq!(current.text(), "🦑é中");
        let picture = Frame::from_module(&Module::new(Kind::Picture)).unwrap();
        for _ in 0..100 {
            if live.process(&current, &picture, &seed, &m, 1000.0, true) {
                std::mem::swap(&mut current, &mut live.work);
            }
        }
        assert_eq!(current.len, TEXT_LIMIT);
        assert!(current.text().chars().all(|c| " .:-=+*#%@".contains(c)));
        let p = Module::new(Kind::Picture);
        let mut converted = picture.clone();
        let mut image_live = Live::new(&picture);
        for _ in 0..256 {
            if image_live.process(&converted, &current, &picture, &p, 1000.0, true) {
                std::mem::swap(&mut converted, &mut image_live.work);
            }
        }
        assert!(converted.image);
        assert_ne!(converted, picture);
    }
    #[test]
    fn example_roundtrips_routes_and_transformation_parameters() {
        let p = demo_project();
        let decoded = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p, decoded);
        let graph = crate::graph::Graph::from_project(&decoded);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        assert!(graph.edges.iter().any(|e| e.feedback));
        assert_eq!(
            graph
                .edges
                .iter()
                .filter(|e| e.conversion == crate::media::Conversion::Media)
                .count(),
            2
        );
    }
}
