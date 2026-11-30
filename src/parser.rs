use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Osc,
    Noise,
    Vca,
    Lpf,
    Hpf,
    Delay,
    Lfo,
    Adsr,
    Mix,
    Out,
    Bpf,
    Notch,
    Drive,
    Clip,
    Fold,
    Rectify,
    Slew,
    Dc,
    Ring,
    Crush,
    Hold,
    Clock,
    Invert,
    Gain,
    Steps,
    Curve,
    Divider,
    Multiplier,
    Swing,
    GateLength,
    Quantizer,
    Multiply,
    Compare,
    Switch,
    Scope,
    Lpg,
    Apf,
    Comb,
    Modal,
    Crossfade,
    Follower,
    Reduce,
    Random,
    Offset,
    AudioFile,
    Sampler,
    Granular,
    ImageFile,
    Picture,
    TextFx,
    TextFile,
    ByteFile,
    Tts,
    Convert,
    Keyboard,
    PianoRoll,
    Pan,
    Transpose,
    Compressor,
    Phaser,
    Flanger,
    Chorus,
    Reverb,
    Tremolo,
    NoiseGate,
    DcBlock,
    Minimum,
    Maximum,
    Wrap,
    Kick,
    Snare,
    Hat,
    Synth,
    ColorNoise,
    Dust,
    Crackle,
    Logistic,
    Lorenz,
    Gendy,
    Wavetable,
    Struck,
    Plucked,
    Bowed,
    Blown,
    LineWave,
    LineMotion,
    LineFilter,
    LineShape,
    LineSpectrum,
    LinePartials,
    /// Hands notes to the copies of a poly voice; never a box.
    Voices,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Osc => "Oscillator",
            Self::Noise => "Noise generator",
            Self::Vca => "Voltage-controlled amplifier",
            Self::Lpf => "Low-pass filter",
            Self::Hpf => "High-pass filter",
            Self::Delay => "Delay",
            Self::Lfo => "Low-frequency oscillator",
            Self::Adsr => "Envelope · hold G to gate",
            Self::Mix => "Four-channel mixer",
            Self::Out => "Audio output",
            Self::Bpf => "Band-pass filter",
            Self::Notch => "Notch filter",
            Self::Drive => "Soft overdrive",
            Self::Clip => "Hard clipper",
            Self::Fold => "Wavefolder",
            Self::Rectify => "Full-wave rectifier",
            Self::Slew => "Slew limiter",
            Self::Dc => "Constant control",
            Self::Ring => "Ring modulator",
            Self::Crush => "Bit crusher",
            Self::Hold => "Sample & hold",
            Self::Clock => "Clock / pulse",
            Self::Invert => "Polarity inverter",
            Self::Gain => "Gain / attenuator",
            Self::Steps => "Step sequencer",
            Self::Curve => "Drawn function",
            Self::Divider => "Clock divider",
            Self::Multiplier => "Clock multiplier",
            Self::Swing => "Swing clock",
            Self::GateLength => "Gate length",
            Self::Quantizer => "Pitch quantizer",
            Self::Multiply => "Multiply two signals",
            Self::Compare => "Signal comparator",
            Self::Switch => "Two-way signal switch",
            Self::Scope => "Signal scope",
            Self::Lpg => "Low-pass gate",
            Self::Apf => "All-pass filter",
            Self::Comb => "Comb resonator",
            Self::Modal => "Drawable resonator bank",
            Self::Crossfade => "Signal crossfader",
            Self::Follower => "Envelope follower",
            Self::Reduce => "Sample-rate reducer",
            Self::Random => "Random voltage",
            Self::Offset => "Offset / scale",
            Self::AudioFile => "Audio file · samples",
            Self::Sampler => "Sampler · drop an audio file",
            Self::Granular => "Granular · drop an audio file",
            Self::Picture => "Live picture · transform and feed back",
            Self::TextFx => "Live text · transform and feed back",
            Self::ImageFile => "Image · brightness and RGB",
            Self::TextFile => "Text · Unicode characters",
            Self::ByteFile => "Data · raw bytes",
            Self::Tts => "Local speech / vowel synthesizer",
            Self::Convert => "Explicit signal converter",
            Self::Keyboard => "Playable keyboard",
            Self::PianoRoll => "Piano roll · 8 voices",
            Self::Pan => "Stereo panner",
            Self::Transpose => "Pitch transposer",
            Self::Compressor => "Dynamics compressor",
            Self::Phaser => "Four-stage phaser",
            Self::Flanger => "Flanger",
            Self::Chorus => "Three-voice chorus",
            Self::Reverb => "Algorithmic reverb",
            Self::Tremolo => "Tremolo",
            Self::NoiseGate => "Noise gate",
            Self::DcBlock => "DC blocker",
            Self::Minimum => "Minimum of two signals",
            Self::Maximum => "Maximum of two signals",
            Self::Wrap => "Wave wrapper",
            Self::Kick => "Kick drum",
            Self::Snare => "Snare drum",
            Self::Hat => "Hi-hat",
            Self::Synth => "Synth voice",
            Self::ColorNoise => "Coloured noise",
            Self::Dust => "Random impulses",
            Self::Crackle => "Chaotic crackle",
            Self::Logistic => "Logistic map",
            Self::Lorenz => "Lorenz attractor",
            Self::Gendy => "Stochastic wave",
            Self::Wavetable => "Wavetable",
            Self::Struck => "Struck bar",
            Self::Plucked => "Plucked string",
            Self::Bowed => "Bowed string",
            Self::Blown => "Blown pipe",
            Self::LineWave => "Drawn waveform",
            Self::LineMotion => "Drawn envelope or motion",
            Self::LineFilter => "Drawn filter",
            Self::LineShape => "Drawn distortion",
            Self::LinePartials => "Drawn partials",
            Self::Voices => "Voices",
            Self::LineSpectrum => "Drawn spectrum",
        }
    }
    pub fn outputs(self) -> &'static [Output] {
        match self {
            Self::Pan => &[Output::Main, Output::Left, Output::Right],
            Self::Lorenz => &[Output::Main, Output::Left, Output::Right],
            Self::Dust => &[Output::Main, Output::Trigger],
            Self::PianoRoll => &PIANO_OUTPUTS,
            Self::Keyboard => &[
                Output::Main,
                Output::Gate,
                Output::Trigger,
                Output::Velocity,
                Output::Raw,
                Output::Phase,
                Output::End,
            ],
            Self::Compressor => &[Output::Main, Output::Envelope],
            Self::ImageFile | Self::Picture => &[
                Output::Main,
                Output::Red,
                Output::Green,
                Output::Blue,
                Output::Phase,
            ],
            Self::TextFile | Self::TextFx | Self::ByteFile => {
                &[Output::Main, Output::Raw, Output::Phase]
            }
            Self::AudioFile => &[Output::Main, Output::Envelope, Output::Phase],
            Self::Sampler | Self::Granular => {
                &[Output::Main, Output::Envelope, Output::Phase, Output::End]
            }
            Self::Tts => &[Output::Main, Output::Phase],
            Self::Steps => &[
                Output::Main,
                Output::Gate,
                Output::Trigger,
                Output::Phase,
                Output::End,
                Output::Row2,
                Output::Row3,
                Output::Row4,
                Output::Row5,
                Output::Row6,
                Output::Row7,
                Output::Row8,
            ],
            Self::Clock | Self::Divider | Self::Multiplier | Self::Swing => {
                &[Output::Main, Output::Trigger, Output::Phase]
            }
            Self::Curve | Self::LineMotion => &[Output::Main, Output::Phase, Output::End],
            _ => &[Output::Main],
        }
    }
    pub fn output_label(self, output: Output) -> &'static str {
        match output {
            Output::Main => match self {
                Self::Keyboard | Self::PianoRoll | Self::Transpose => "Pitch Hz",
                Self::Pan => "Stereo",
                Self::Lorenz => "X",
                Self::ImageFile | Self::Picture => "Light",
                Self::TextFx => "0…1",
                Self::TextFile => "Code",
                Self::ByteFile => "0…1",
                Self::Steps | Self::Curve | Self::Quantizer => "Value",
                Self::Clock | Self::Divider | Self::Multiplier | Self::Swing | Self::GateLength => {
                    "Gate"
                }
                _ => "Out",
            },
            Output::Voice1Pitch => "V1 Hz",
            Output::Voice1Gate => "V1 Gate",
            Output::Voice1Trigger => "V1 Trig",
            Output::Voice1Velocity => "V1 Vel",
            Output::Voice2Pitch => "V2 Hz",
            Output::Voice2Gate => "V2 Gate",
            Output::Voice2Trigger => "V2 Trig",
            Output::Voice2Velocity => "V2 Vel",
            Output::Voice3Pitch => "V3 Hz",
            Output::Voice3Gate => "V3 Gate",
            Output::Voice3Trigger => "V3 Trig",
            Output::Voice3Velocity => "V3 Vel",
            Output::Voice4Pitch => "V4 Hz",
            Output::Voice4Gate => "V4 Gate",
            Output::Voice4Trigger => "V4 Trig",
            Output::Voice4Velocity => "V4 Vel",
            Output::Voice5Pitch => "V5 Hz",
            Output::Voice5Gate => "V5 Gate",
            Output::Voice5Trigger => "V5 Trig",
            Output::Voice5Velocity => "V5 Vel",
            Output::Voice6Pitch => "V6 Hz",
            Output::Voice6Gate => "V6 Gate",
            Output::Voice6Trigger => "V6 Trig",
            Output::Voice6Velocity => "V6 Vel",
            Output::Voice7Pitch => "V7 Hz",
            Output::Voice7Gate => "V7 Gate",
            Output::Voice7Trigger => "V7 Trig",
            Output::Voice7Velocity => "V7 Vel",
            Output::Voice8Pitch => "V8 Hz",
            Output::Voice8Gate => "V8 Gate",
            Output::Voice8Trigger => "V8 Trig",
            Output::Voice8Velocity => "V8 Vel",
            Output::Row2 => "Row 2",
            Output::Row3 => "Row 3",
            Output::Row4 => "Row 4",
            Output::Row5 => "Row 5",
            Output::Row6 => "Row 6",
            Output::Row7 => "Row 7",
            Output::Row8 => "Row 8",
            Output::Left if self == Self::Lorenz => "Y",
            Output::Right if self == Self::Lorenz => "Z",
            Output::Left => "Left",
            Output::Right => "Right",
            Output::Velocity => "Velocity",
            Output::Gate => "Gate",
            Output::Trigger => "Trigger",
            Output::Phase => "Phase",
            Output::End => "End",
            Output::Red => "Red",
            Output::Green => "Green",
            Output::Blue => "Blue",
            Output::Raw => "Raw",
            Output::Envelope => "Level",
        }
    }
    pub fn has_input(self) -> bool {
        !matches!(
            self,
            Self::Osc
                | Self::Lfo
                | Self::Noise
                | Self::Random
                | Self::Adsr
                | Self::Dc
                | Self::Clock
                | Self::Steps
                | Self::Curve
                | Self::Keyboard
                | Self::PianoRoll
                | Self::Synth
                | Self::ColorNoise
                | Self::Dust
                | Self::Crackle
                | Self::Logistic
                | Self::Lorenz
                | Self::Gendy
                | Self::Wavetable
                | Self::LineWave
                | Self::LinePartials
                | Self::LineMotion
        )
    }
    pub fn parameters(self) -> &'static [Param] {
        use Param::*;
        match self {
            Self::Picture => &[
                FrameRate, Position, Y, Speed, ShiftX, ShiftY, Rotate, Brightness, Contrast,
                Feedback, Freeze, Reset, Amplitude,
            ],
            Self::TextFx => &[
                FrameRate, Position, Speed, CharShift, Scroll, Scramble, Feedback, Freeze, Reset,
                Amplitude,
            ],
            Self::Keyboard => &[Root, Note, Velocity, Gate],
            Self::PianoRoll => &[
                Frequency, ClockInput, Reset, Position, Length, Root, Semitones,
            ],
            Self::Phaser => &[Frequency, Depth, Cutoff, Feedback, Mix, Amplitude],
            Self::Flanger | Self::Chorus => &[Frequency, Depth, Time, Feedback, Mix, Amplitude],
            Self::Reverb => &[Release, Cutoff, Mix, Amplitude],
            Self::Tremolo => &[Frequency, Mix, Amplitude],
            Self::NoiseGate => &[Threshold, Attack, Release, Amplitude],
            Self::DcBlock => &[Cutoff],
            Self::Minimum | Self::Maximum => &[Operand],
            Self::Wrap => &[Drive, Amplitude],
            Self::Pan => &[Pan, Amplitude],
            Self::Transpose => &[Semitones],
            Self::Compressor => &[Threshold, Ratio, Attack, Release, Amplitude],
            Self::Out => &[Amplitude, LeftInput, RightInput],
            Self::Sampler => &[
                Trigger,
                Position,
                EndPosition,
                Speed,
                Semitones,
                Loop,
                Reset,
                Amplitude,
            ],
            Self::Granular => &[
                Trigger, Position, Speed, Semitones, GrainSize, Density, Spread, Gate, Loop, Reset,
                Amplitude,
            ],
            Self::AudioFile => &[Trigger, Position, Speed, Loop, Reset, Amplitude],
            Self::TextFile | Self::ByteFile => &[Position, Speed, Loop, Reset, Amplitude],
            Self::ImageFile => &[Position, Y, Speed, Loop, Amplitude],
            Self::Tts => &[
                Trigger,
                Frequency,
                Speed,
                Phoneme,
                Formant,
                Voicing,
                Breathiness,
                Loop,
                Reset,
                Amplitude,
            ],
            Self::Convert => &[Select, Amplitude],
            Self::Osc | Self::Lfo | Self::Ring | Self::LineWave | Self::LinePartials => {
                &[Frequency, Amplitude]
            }
            Self::Kick => &[Trigger, Velocity, Frequency, Depth, Decay, Drive, Amplitude],
            Self::Snare => &[
                Trigger, Velocity, Frequency, Decay, Mix, Brightness, Amplitude,
            ],
            Self::Hat => &[Trigger, Velocity, Frequency, Decay, Brightness, Amplitude],
            Self::Synth => &[
                Frequency, Gate, Velocity, Width, Cutoff, Resonance, Depth, Attack, Decay, Sustain,
                Release, Amplitude,
            ],
            Self::ColorNoise => &[Frequency, Brightness, Amplitude],
            Self::Dust => &[Density, Amplitude],
            Self::Crackle | Self::Logistic | Self::Lorenz => &[Frequency, Depth, Amplitude],
            Self::Gendy => &[Frequency, Depth, Spread, Amplitude],
            Self::Wavetable => &[Frequency, Position, Amplitude],
            Self::Struck => &[
                Trigger, Velocity, Frequency, Decay, Position, Brightness, Material, Amplitude,
            ],
            Self::Plucked => &[
                Trigger, Velocity, Frequency, Decay, Position, Brightness, Amplitude,
            ],
            Self::Bowed => &[
                Gate, Velocity, Frequency, Depth, Position, Brightness, Attack, Release, Amplitude,
            ],
            Self::Blown => &[
                Gate,
                Velocity,
                Frequency,
                Breathiness,
                Brightness,
                Attack,
                Release,
                Amplitude,
            ],
            Self::LineMotion => &[Trigger, Time, Loop, Amplitude],
            Self::LineFilter | Self::LineSpectrum => &[Mix, Amplitude],
            Self::LineShape => &[Drive, Amplitude],
            Self::Clock => &[Frequency, Reset, Width, Amplitude],
            Self::Steps => &[
                Frequency, ClockInput, Reset, Position, Direction, Length, Width,
            ],
            Self::Curve => &[Frequency, Reset, Position, Amplitude],
            Self::Divider | Self::Multiplier => &[Frequency, Ratio, Reset, Width],
            Self::Swing => &[Frequency, Swing, Reset, Width],
            Self::GateLength => &[Time, Reset],
            Self::Quantizer => &[Root],
            Self::Multiply => &[Operand],
            Self::Compare => &[Threshold],
            Self::Switch => &[Operand, Select],
            Self::Scope => &[],
            Self::Lpg => &[Gate, Cutoff, Attack, Release, Amplitude],
            Self::Apf => &[Cutoff],
            Self::Comb => &[Time, Feedback, Cutoff, Mix],
            Self::Modal => &[
                Frequency, Material, Brightness, Decay, Mix, Reset, Amplitude,
            ],
            Self::Crossfade => &[Operand, Mix, Amplitude],
            Self::Follower => &[Attack, Release, Amplitude],
            Self::Reduce | Self::Random => &[Frequency, Amplitude],
            Self::Offset => &[Amplitude, Value],
            Self::Mix => &[
                Amplitude, LevelA, Operand, LevelB, InputC, LevelC, InputD, LevelD,
            ],
            Self::Lpf | Self::Hpf | Self::Bpf | Self::Notch => &[Cutoff, Resonance],
            Self::Delay => &[Time, Feedback, Mix],
            Self::Adsr => &[Gate, Attack, Decay, Sustain, Release, Amplitude],
            Self::Drive | Self::Fold => &[Drive, Amplitude],
            Self::Clip => &[Threshold, Amplitude],
            Self::Crush => &[Bits, Amplitude],
            Self::Dc => &[Value],
            Self::Slew => &[Time],
            Self::Hold => &[Frequency, Gate, Amplitude],
            _ => &[Amplitude],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(usize)]
pub enum Output {
    #[default]
    Main,
    Gate,
    Trigger,
    Phase,
    End,
    Red,
    Green,
    Blue,
    Raw,
    Envelope,
    Left,
    Right,
    Velocity,
    Row2,
    Row3,
    Row4,
    Row5,
    Row6,
    Row7,
    Row8,
    Voice1Pitch,
    Voice1Gate,
    Voice1Trigger,
    Voice1Velocity,
    Voice2Pitch,
    Voice2Gate,
    Voice2Trigger,
    Voice2Velocity,
    Voice3Pitch,
    Voice3Gate,
    Voice3Trigger,
    Voice3Velocity,
    Voice4Pitch,
    Voice4Gate,
    Voice4Trigger,
    Voice4Velocity,
    Voice5Pitch,
    Voice5Gate,
    Voice5Trigger,
    Voice5Velocity,
    Voice6Pitch,
    Voice6Gate,
    Voice6Trigger,
    Voice6Velocity,
    Voice7Pitch,
    Voice7Gate,
    Voice7Trigger,
    Voice7Velocity,
    Voice8Pitch,
    Voice8Gate,
    Voice8Trigger,
    Voice8Velocity,
}
pub const OUTPUTS: usize = Output::Voice8Velocity as usize + 1;
pub const VOICES: usize = 8;
/// Each voice exposes pitch (Hz), gate, trigger, and velocity in that order.
pub const VOICE_OUTPUTS: [[Output; 4]; VOICES] = [
    [
        Output::Voice1Pitch,
        Output::Voice1Gate,
        Output::Voice1Trigger,
        Output::Voice1Velocity,
    ],
    [
        Output::Voice2Pitch,
        Output::Voice2Gate,
        Output::Voice2Trigger,
        Output::Voice2Velocity,
    ],
    [
        Output::Voice3Pitch,
        Output::Voice3Gate,
        Output::Voice3Trigger,
        Output::Voice3Velocity,
    ],
    [
        Output::Voice4Pitch,
        Output::Voice4Gate,
        Output::Voice4Trigger,
        Output::Voice4Velocity,
    ],
    [
        Output::Voice5Pitch,
        Output::Voice5Gate,
        Output::Voice5Trigger,
        Output::Voice5Velocity,
    ],
    [
        Output::Voice6Pitch,
        Output::Voice6Gate,
        Output::Voice6Trigger,
        Output::Voice6Velocity,
    ],
    [
        Output::Voice7Pitch,
        Output::Voice7Gate,
        Output::Voice7Trigger,
        Output::Voice7Velocity,
    ],
    [
        Output::Voice8Pitch,
        Output::Voice8Gate,
        Output::Voice8Trigger,
        Output::Voice8Velocity,
    ],
];
const PIANO_OUTPUTS: [Output; 39] = [
    Output::Main,
    Output::Gate,
    Output::Trigger,
    Output::Velocity,
    Output::Raw,
    Output::Phase,
    Output::End,
    Output::Voice1Pitch,
    Output::Voice1Gate,
    Output::Voice1Trigger,
    Output::Voice1Velocity,
    Output::Voice2Pitch,
    Output::Voice2Gate,
    Output::Voice2Trigger,
    Output::Voice2Velocity,
    Output::Voice3Pitch,
    Output::Voice3Gate,
    Output::Voice3Trigger,
    Output::Voice3Velocity,
    Output::Voice4Pitch,
    Output::Voice4Gate,
    Output::Voice4Trigger,
    Output::Voice4Velocity,
    Output::Voice5Pitch,
    Output::Voice5Gate,
    Output::Voice5Trigger,
    Output::Voice5Velocity,
    Output::Voice6Pitch,
    Output::Voice6Gate,
    Output::Voice6Trigger,
    Output::Voice6Velocity,
    Output::Voice7Pitch,
    Output::Voice7Gate,
    Output::Voice7Trigger,
    Output::Voice7Velocity,
    Output::Voice8Pitch,
    Output::Voice8Gate,
    Output::Voice8Trigger,
    Output::Voice8Velocity,
];
impl Output {
    pub fn voice(self) -> Option<(usize, usize)> {
        let index = self as usize;
        (index >= Self::Voice1Pitch as usize).then(|| {
            let index = index - Self::Voice1Pitch as usize;
            (index / 4, index % 4)
        })
    }
}

/// Stable parameter identities; labels and text line positions never define routing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Param {
    Frequency,
    Amplitude,
    Cutoff,
    Resonance,
    Time,
    Feedback,
    Mix,
    Attack,
    Decay,
    Sustain,
    Release,
    Drive,
    Threshold,
    Bits,
    Value,
    Gate,
    ClockInput,
    Reset,
    Position,
    Direction,
    Length,
    Width,
    Ratio,
    Swing,
    Operand,
    Select,
    Root,
    InputC,
    InputD,
    LevelA,
    LevelB,
    LevelC,
    LevelD,
    Speed,
    Loop,
    Y,
    Phoneme,
    Formant,
    Voicing,
    Breathiness,
    Trigger,
    Note,
    Velocity,
    Pan,
    Semitones,
    LeftInput,
    RightInput,
    Depth,
    EndPosition,
    GrainSize,
    Density,
    Spread,
    FrameRate,
    Freeze,
    ShiftX,
    ShiftY,
    Rotate,
    Brightness,
    Contrast,
    CharShift,
    Scroll,
    Scramble,
    Material,
}
pub const PARAMS: usize = Param::Material as usize + 1;
impl Param {
    pub fn label(self) -> &'static str {
        match self {
            Self::Frequency => "Frequency",
            Self::Amplitude => "Gain",
            Self::Cutoff => "Cutoff",
            Self::Resonance => "Resonance",
            Self::Time => "Time",
            Self::Feedback => "Feedback",
            Self::Mix => "Mix",
            Self::Attack => "Attack",
            Self::Decay => "Decay",
            Self::Sustain => "Sustain",
            Self::Release => "Release",
            Self::Drive => "Drive",
            Self::Threshold => "Threshold",
            Self::Bits => "Bits",
            Self::Value => "Value",
            Self::Gate => "Gate",
            Self::ClockInput => "Clock",
            Self::Reset => "Reset",
            Self::Position => "Position",
            Self::Direction => "Direction",
            Self::Length => "Length",
            Self::Width => "Gate width",
            Self::Ratio => "Ratio",
            Self::Swing => "Swing",
            Self::Operand => "B input",
            Self::Select => "Select",
            Self::Root => "Root note",
            Self::InputC => "C input",
            Self::InputD => "D input",
            Self::LevelA => "A level",
            Self::LevelB => "B level",
            Self::LevelC => "C level",
            Self::LevelD => "D level",
            Self::Breathiness => "Breathiness",
            Self::Trigger => "Trigger",
            Self::Voicing => "Voicing",
            Self::Formant => "Formant shift",
            Self::Phoneme => "Vowel index",
            Self::Y => "Y position",
            Self::Loop => "Loop",
            Self::Note => "Note",
            Self::Velocity => "Velocity",
            Self::Pan => "Pan",
            Self::Semitones => "Semitones",
            Self::LeftInput => "Left input",
            Self::RightInput => "Right input",
            Self::Speed => "Speed",
            Self::Depth => "Depth",
            Self::EndPosition => "Sample end",
            Self::GrainSize => "Grain size",
            Self::Density => "Grains / second",
            Self::FrameRate => "Frame rate",
            Self::Freeze => "Freeze",
            Self::ShiftX => "Shift X",
            Self::ShiftY => "Shift Y",
            Self::Rotate => "Rotation",
            Self::Brightness => "Brightness",
            Self::Contrast => "Contrast",
            Self::CharShift => "Character shift",
            Self::Scroll => "Text scroll",
            Self::Scramble => "Scramble",
            Self::Material => "Material",
            Self::Spread => "Position spread",
        }
    }
    pub fn unit(self) -> &'static str {
        match self {
            Self::Frequency | Self::Cutoff => "Hz",
            Self::Time | Self::Attack | Self::Decay | Self::Release | Self::GrainSize => "s",
            _ => "",
        }
    }
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Frequency => &["FREQ", "FREQUENCY", "RATE", "HZ", "BPM"],
            Self::Amplitude => &["GAIN", "AMP", "AMPLITUDE"],
            Self::Cutoff => &["CUTOFF", "HZ"],
            Self::Resonance => &["Q", "RESONANCE"],
            Self::Time => &["TIME"],
            Self::Feedback => &["FEEDBACK", "FB"],
            Self::Mix => &["MIX"],
            Self::Attack => &["ATTACK", "A"],
            Self::Decay => &["DECAY", "D"],
            Self::Sustain => &["SUSTAIN", "S"],
            Self::Release => &["RELEASE", "R"],
            Self::Drive => &["DRIVE"],
            Self::Threshold => &["THRESHOLD", "THRESH"],
            Self::Bits => &["BITS"],
            Self::Value => &["VALUE", "OFFSET"],
            Self::Gate => &["GATE"],
            Self::ClockInput => &["CLOCK"],
            Self::Reset => &["RESET"],
            Self::Position => &["POSITION"],
            Self::Direction => &["DIRECTION"],
            Self::Length => &["LENGTH"],
            Self::Width => &["WIDTH"],
            Self::Ratio => &["RATIO"],
            Self::Swing => &["SWING"],
            Self::Operand => &["BINPUT"],
            Self::Select => &["SELECT"],
            Self::Root => &["ROOT"],
            Self::InputC => &["CINPUT"],
            Self::InputD => &["DINPUT"],
            Self::LevelA => &["LEVELA"],
            Self::LevelB => &["LEVELB"],
            Self::LevelC => &["LEVELC"],
            Self::LevelD => &["LEVELD"],
            Self::Breathiness => &["BREATHINESS"],
            Self::Trigger => &["TRIGGER", "TRIG"],
            Self::Voicing => &["VOICING"],
            Self::Formant => &["FORMANT"],
            Self::Phoneme => &["PHONEME"],
            Self::Y => &["Y"],
            Self::Loop => &["LOOP"],
            Self::Note => &["NOTE"],
            Self::Velocity => &["VELOCITY"],
            Self::Pan => &["PAN"],
            Self::Semitones => &["SEMITONES"],
            Self::LeftInput => &["LEFT"],
            Self::RightInput => &["RIGHT"],
            Self::Speed => &["SPEED"],
            Self::Depth => &["DEPTH"],
            Self::EndPosition => &["END"],
            Self::GrainSize => &["GRAINSIZE", "GRAIN"],
            Self::Density => &["DENSITY"],
            Self::FrameRate => &["FRAMERATE"],
            Self::Freeze => &["FREEZE"],
            Self::ShiftX => &["SHIFTX"],
            Self::ShiftY => &["SHIFTY"],
            Self::Rotate => &["ROTATE"],
            Self::Brightness => &["BRIGHTNESS"],
            Self::Contrast => &["CONTRAST"],
            Self::CharShift => &["CHARSHIFT"],
            Self::Scroll => &["SCROLL"],
            Self::Scramble => &["SCRAMBLE"],
            Self::Material => &["MATERIAL"],
            Self::Spread => &["SPREAD"],
        }
    }
    pub fn value(self, m: &Module) -> f32 {
        *self.value_ref(m)
    }
    fn value_ref(self, m: &Module) -> &f32 {
        match self {
            Self::Frequency => &m.frequency,
            Self::Amplitude => &m.amplitude,
            Self::Cutoff => &m.cutoff,
            Self::Resonance => &m.resonance,
            Self::Time => &m.time,
            Self::Feedback => &m.feedback,
            Self::Mix => &m.mix,
            Self::Attack => &m.attack,
            Self::Decay => &m.decay,
            Self::Sustain => &m.sustain,
            Self::Release => &m.release,
            Self::Drive => &m.drive,
            Self::Threshold => &m.threshold,
            Self::Bits => &m.bits,
            Self::Value => &m.value,
            Self::Gate => &m.gate,
            Self::ClockInput => &m.clock,
            Self::Reset => &m.reset,
            Self::Position => &m.position,
            Self::Direction => &m.direction,
            Self::Length => &m.length,
            Self::Width => &m.width,
            Self::Ratio => &m.ratio,
            Self::Swing => &m.swing,
            Self::Operand => &m.operand,
            Self::Select => &m.select,
            Self::Root => &m.root,
            Self::InputC => &m.input_c,
            Self::InputD => &m.input_d,
            Self::LevelA => &m.level_a,
            Self::LevelB => &m.level_b,
            Self::LevelC => &m.level_c,
            Self::LevelD => &m.level_d,
            Self::Breathiness => &m.breathiness,
            Self::Trigger => &m.trigger,
            Self::Voicing => &m.voicing,
            Self::Formant => &m.formant,
            Self::Phoneme => &m.phoneme,
            Self::Y => &m.y,
            Self::Loop => &m.looping,
            Self::Note => &m.note,
            Self::Velocity => &m.velocity,
            Self::Pan => &m.pan,
            Self::Semitones => &m.semitones,
            Self::LeftInput => &m.left_input,
            Self::RightInput => &m.right_input,
            Self::Speed => &m.speed,
            Self::Depth => &m.depth,
            Self::EndPosition => &m.end_position,
            Self::GrainSize => &m.grain_size,
            Self::Density => &m.density,
            Self::FrameRate => &m.frame_rate,
            Self::Freeze => &m.freeze,
            Self::ShiftX => &m.shift_x,
            Self::ShiftY => &m.shift_y,
            Self::Rotate => &m.rotate,
            Self::Brightness => &m.brightness,
            Self::Contrast => &m.contrast,
            Self::CharShift => &m.char_shift,
            Self::Scroll => &m.scroll,
            Self::Scramble => &m.scramble,
            Self::Material => &m.material,
            Self::Spread => &m.spread,
        }
    }
    pub fn value_mut(self, m: &mut Module) -> &mut f32 {
        match self {
            Self::Frequency => &mut m.frequency,
            Self::Amplitude => &mut m.amplitude,
            Self::Cutoff => &mut m.cutoff,
            Self::Resonance => &mut m.resonance,
            Self::Time => &mut m.time,
            Self::Feedback => &mut m.feedback,
            Self::Mix => &mut m.mix,
            Self::Attack => &mut m.attack,
            Self::Decay => &mut m.decay,
            Self::Sustain => &mut m.sustain,
            Self::Release => &mut m.release,
            Self::Drive => &mut m.drive,
            Self::Threshold => &mut m.threshold,
            Self::Bits => &mut m.bits,
            Self::Value => &mut m.value,
            Self::Gate => &mut m.gate,
            Self::ClockInput => &mut m.clock,
            Self::Reset => &mut m.reset,
            Self::Position => &mut m.position,
            Self::Direction => &mut m.direction,
            Self::Length => &mut m.length,
            Self::Width => &mut m.width,
            Self::Ratio => &mut m.ratio,
            Self::Swing => &mut m.swing,
            Self::Operand => &mut m.operand,
            Self::Select => &mut m.select,
            Self::Root => &mut m.root,
            Self::InputC => &mut m.input_c,
            Self::InputD => &mut m.input_d,
            Self::LevelA => &mut m.level_a,
            Self::LevelB => &mut m.level_b,
            Self::LevelC => &mut m.level_c,
            Self::LevelD => &mut m.level_d,
            Self::Breathiness => &mut m.breathiness,
            Self::Trigger => &mut m.trigger,
            Self::Voicing => &mut m.voicing,
            Self::Formant => &mut m.formant,
            Self::Phoneme => &mut m.phoneme,
            Self::Y => &mut m.y,
            Self::Loop => &mut m.looping,
            Self::Note => &mut m.note,
            Self::Velocity => &mut m.velocity,
            Self::Pan => &mut m.pan,
            Self::Semitones => &mut m.semitones,
            Self::LeftInput => &mut m.left_input,
            Self::RightInput => &mut m.right_input,
            Self::Speed => &mut m.speed,
            Self::Depth => &mut m.depth,
            Self::EndPosition => &mut m.end_position,
            Self::GrainSize => &mut m.grain_size,
            Self::Density => &mut m.density,
            Self::FrameRate => &mut m.frame_rate,
            Self::Freeze => &mut m.freeze,
            Self::ShiftX => &mut m.shift_x,
            Self::ShiftY => &mut m.shift_y,
            Self::Rotate => &mut m.rotate,
            Self::Brightness => &mut m.brightness,
            Self::Contrast => &mut m.contrast,
            Self::CharShift => &mut m.char_shift,
            Self::Scroll => &mut m.scroll,
            Self::Scramble => &mut m.scramble,
            Self::Material => &mut m.material,
            Self::Spread => &mut m.spread,
        }
    }
    pub fn default_amount(self) -> f32 {
        match self {
            Self::Frequency => 100.0,
            Self::Cutoff => 1000.0,
            Self::Time => 0.1,
            Self::Attack | Self::Decay | Self::Release => 0.1,
            Self::Bits => 4.0,
            _ => 1.0,
        }
    }
    /// Practical base-control ranges. Explicit module text and modulation may
    /// exceed these where the DSP supports it (for example audio-rate clocks).
    pub fn edit_range(self, kind: Kind) -> std::ops::RangeInclusive<f32> {
        match self {
            Self::FrameRate => 0.25..=30.0,
            Self::Freeze => 0.0..=1.0,
            Self::ShiftX => -1.0..=1.0,
            Self::ShiftY => -1.0..=1.0,
            Self::Rotate => -180.0..=180.0,
            Self::Brightness
                if matches!(
                    kind,
                    Kind::Modal
                        | Kind::Snare
                        | Kind::Hat
                        | Kind::Struck
                        | Kind::Plucked
                        | Kind::Bowed
                        | Kind::Blown
                ) =>
            {
                0.0..=1.0
            }
            Self::Material => 0.0..=1.0,
            Self::Brightness => -1.0..=1.0,
            Self::Contrast => 0.0..=4.0,
            Self::CharShift => -95.0..=95.0,
            Self::Scroll => -256.0..=256.0,
            Self::Scramble => 0.0..=1.0,
            Self::EndPosition | Self::Spread => 0.0..=1.0,
            Self::GrainSize => 0.005..=0.5,
            Self::Density if kind == Kind::Dust => 0.0..=5000.0,
            Self::Density => 1.0..=100.0,
            Self::Depth
            | Self::Mix
            | Self::Sustain
            | Self::Width
            | Self::Position
            | Self::Y
            | Self::Voicing
            | Self::Breathiness
            | Self::Loop
            | Self::Gate
            | Self::Trigger
            | Self::Reset
            | Self::ClockInput
            | Self::Velocity => 0.0..=1.0,
            Self::Pan | Self::Direction => -1.0..=1.0,
            Self::Note => 0.0..=127.0,
            Self::Semitones => -48.0..=48.0,
            Self::Root if matches!(kind, Kind::Keyboard | Kind::PianoRoll) => 0.0..=104.0,
            Self::Root => 0.0..=127.0,
            Self::Threshold if kind == Kind::Compare => -1.0e6..=1.0e6,
            Self::Threshold if kind == Kind::Compressor => 0.001..=1.0,
            Self::Threshold if kind == Kind::NoiseGate => 0.0001..=1.0,
            Self::Threshold => 0.0001..=10.0,
            Self::Time if kind == Kind::Flanger => 0.0001..=0.02,
            Self::Time if kind == Kind::Chorus => 0.005..=0.05,
            Self::Time if kind == Kind::LineMotion => 0.005..=30.0,
            Self::Time => 0.000021..=2.0,
            Self::Release if kind == Kind::Reverb => 0.05..=10.0,
            Self::Decay if kind == Kind::Modal => 0.02..=10.0,
            Self::Attack | Self::Decay | Self::Release => 0.001..=10.0,
            Self::Speed if kind == Kind::Tts => -8.0..=8.0,
            Self::Speed => -16.0..=16.0,
            Self::Phoneme => 0.0..=4.0,
            Self::Formant => 0.25..=4.0,
            Self::Length => 1.0..=32.0,
            Self::Ratio => 1.0..=64.0,
            Self::Swing => 0.0..=0.95,
            Self::Select => 0.0..=if kind == Kind::Convert { 4.0 } else { 1.0 },
            Self::Feedback if crate::live_media::is_live(kind) => 0.0..=1.0,
            Self::Feedback if matches!(kind, Kind::Phaser | Kind::Flanger | Kind::Chorus) => {
                -0.95..=0.95
            }
            Self::Feedback => -1.0..=1.0,
            Self::Frequency if kind == Kind::Clock => (1.0 / 60.0)..=10.0, // 1–600 BPM
            Self::Frequency
                if matches!(
                    kind,
                    Kind::Steps
                        | Kind::PianoRoll
                        | Kind::Curve
                        | Kind::Divider
                        | Kind::Multiplier
                        | Kind::Swing
                ) =>
            {
                0.0..=100.0
            }
            Self::Frequency
                if matches!(
                    kind,
                    Kind::Phaser | Kind::Flanger | Kind::Chorus | Kind::Tremolo
                ) =>
            {
                0.0..=20.0
            }
            Self::Frequency if kind == Kind::Modal => 20.0..=4000.0,
            Self::Frequency if kind == Kind::Tts => 20.0..=960.0,
            Self::Frequency => 0.0..=20000.0,
            Self::Cutoff if kind == Kind::DcBlock => 1.0..=100.0,
            Self::Cutoff => 0.0..=20000.0,
            Self::Resonance => 0.1..=100.0,
            Self::Bits => 1.0..=24.0,
            Self::Drive => 0.0..=100.0,
            Self::Amplitude | Self::LevelA | Self::LevelB | Self::LevelC | Self::LevelD => {
                -16.0..=16.0
            }
            // General-purpose signal constants need signed, wide ranges.
            Self::Operand
            | Self::Value
            | Self::InputC
            | Self::InputD
            | Self::LeftInput
            | Self::RightInput => -1.0e6..=1.0e6,
        }
    }
    pub fn edit_value(self, kind: Kind, value: f32) -> f32 {
        let range = self.edit_range(kind);
        let value = if value.is_nan() { 0.0 } else { value };
        let value = value.clamp(*range.start(), *range.end());
        if matches!(
            self,
            Self::Length
                | Self::Bits
                | Self::Loop
                | Self::Freeze
                | Self::Note
                | Self::Root
                | Self::CharShift
                | Self::Scroll
        ) || self == Self::Ratio && kind != Kind::Compressor
            || self == Self::Select && kind == Kind::Convert
        {
            value.round()
        } else {
            value
        }
    }
    pub fn format_value(self, m: &Module) -> String {
        let value = self.value(m);
        match self {
            Self::FrameRate => format!("{value:.2} /s"),
            Self::Rotate => format!("{value:.1}°"),
            Self::CharShift | Self::Scroll => format!("{value:+.0}"),
            Self::Frequency if m.kind == Kind::Clock => format!("{:.1} BPM", value * 60.0),
            Self::Time | Self::Attack | Self::Decay | Self::Release | Self::GrainSize
                if value.abs() < 1.0 =>
            {
                format!("{:.1} ms", value * 1000.0)
            }
            Self::Time | Self::Attack | Self::Decay | Self::Release | Self::GrainSize => {
                format!("{value:.2} s")
            }
            Self::Frequency | Self::Cutoff if value.abs() >= 1000.0 => {
                format!("{:.2} kHz", value / 1000.0)
            }
            Self::Frequency | Self::Cutoff if value.abs() < 10.0 => format!("{value:.2} Hz"),
            Self::Frequency | Self::Cutoff => format!("{value:.0} Hz"),
            Self::Depth
            | Self::Mix
            | Self::Sustain
            | Self::Width
            | Self::Voicing
            | Self::Breathiness => {
                format!("{:.0}%", value * 100.0)
            }
            Self::Note => crate::sequence::note_name(value),
            Self::Pan => {
                if value.abs() < 0.005 {
                    "Center".into()
                } else {
                    format!(
                        "{} {:.0}%",
                        if value < 0.0 { "L" } else { "R" },
                        value.abs() * 100.0
                    )
                }
            }
            Self::Velocity => format!("{:.0}%", value * 100.0),
            Self::Semitones => format!("{value:+.1} st"),
            Self::Loop | Self::Freeze => {
                if value >= 0.5 {
                    "On".into()
                } else {
                    "Off".into()
                }
            }
            Self::Ratio if m.kind == Kind::Compressor => format!("{value:.2}:1"),
            Self::Length | Self::Ratio | Self::Bits => format!("{value:.0}"),
            Self::Speed | Self::Formant => format!("{value:.2}×"),
            _ => format!("{value:.3}"),
        }
    }
    pub fn write(self, text: &mut String, value: f32) {
        set_parameter(
            text,
            self.keys(),
            &format!("{} {:.6} {}", self.keys()[0], value, self.unit()),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    Sine,
    Saw,
    Square,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub kind: Kind,
    pub frequency: f32,
    pub amplitude: f32,
    pub cutoff: f32,
    pub resonance: f32,
    pub time: f32,
    pub feedback: f32,
    pub mix: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub drive: f32,
    pub threshold: f32,
    pub bits: f32,
    pub value: f32,
    pub wave: Wave,
    pub model: crate::filters::Model,
    pub gate: f32,
    pub clock: f32,
    pub reset: f32,
    pub position: f32,
    pub direction: f32,
    pub length: f32,
    pub width: f32,
    pub ratio: f32,
    pub swing: f32,
    pub operand: f32,
    pub select: f32,
    pub root: f32,
    pub input_c: f32,
    pub input_d: f32,
    pub level_a: f32,
    pub level_b: f32,
    pub level_c: f32,
    pub level_d: f32,
    pub breathiness: f32,
    pub trigger: f32,
    pub voicing: f32,
    pub formant: f32,
    pub phoneme: f32,
    pub y: f32,
    pub looping: f32,
    pub note: f32,
    pub velocity: f32,
    pub pan: f32,
    pub semitones: f32,
    pub left_input: f32,
    pub right_input: f32,
    pub speed: f32,
    pub depth: f32,
    pub end_position: f32,
    pub grain_size: f32,
    pub density: f32,
    pub frame_rate: f32,
    pub freeze: f32,
    pub shift_x: f32,
    pub shift_y: f32,
    pub rotate: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub char_shift: f32,
    pub scroll: f32,
    pub scramble: f32,
    pub spread: f32,
    pub material: f32,
    pub modes: [crate::resonator::Mode; crate::resonator::MODES],
    pub roll: std::sync::Arc<crate::instruments::Roll>,
    pub step_rows: std::sync::Arc<Vec<[bool; 32]>>,
    pub pattern: std::sync::Arc<crate::sequence::Pattern>,
    pub drawn: Option<std::sync::Arc<crate::drawn::Stroke>>,
    /// Lines drawn into a WAVETABLE.
    pub waves: std::sync::Arc<Vec<crate::drawn::Stroke>>,
    pub data: Option<std::sync::Arc<crate::media::Prepared>>,
    pub speech: std::sync::Arc<str>,
    pub speech_pcm: Option<std::sync::Arc<crate::media::Prepared>>,
}

impl Module {
    /// Shared canvas geometry in project units, used by cells and cable anchors.
    pub fn step_first_height(&self, height: f32) -> f32 {
        if self.pattern.gate_grid {
            32.0
        } else {
            (height - 104.0 - self.step_rows.len() as f32 * 40.0).max(32.0)
        }
    }

    /// Delay memory is two seconds; a drawn motion can be longer.
    pub fn longest_time(&self) -> f32 {
        if self.kind == Kind::LineMotion {
            30.0
        } else {
            2.0
        }
    }

    pub fn outputs(&self) -> &[Output] {
        let ports = self.kind.outputs();
        if self.kind == Kind::Steps {
            &ports[..5 + self.step_rows.len()]
        } else {
            ports
        }
    }
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            frequency: match kind {
                Kind::Phaser | Kind::Flanger => 0.2,
                Kind::Chorus => 0.8,
                Kind::Tremolo => 4.0,
                Kind::Tts => 120.0,
                Kind::Lfo => 0.3,
                Kind::Random
                | Kind::Clock
                | Kind::Hold
                | Kind::Steps
                | Kind::PianoRoll
                | Kind::Divider
                | Kind::Multiplier
                | Kind::Swing => 2.0,
                Kind::Curve => 0.25,
                Kind::Ring => 40.0,
                Kind::Kick => 50.0,
                Kind::Snare => 180.0,
                Kind::Hat => 400.0,
                Kind::Reduce => 4000.0,
                Kind::ColorNoise => 20000.0,
                Kind::Crackle => 8000.0,
                Kind::Logistic => 8.0,
                Kind::Lorenz => 1.0,
                Kind::Gendy => 110.0,
                _ => 220.0,
            },
            amplitude: if matches!(
                kind,
                Kind::Osc
                    | Kind::Noise
                    | Kind::LineWave
                    | Kind::LinePartials
                    | Kind::Synth
                    | Kind::ColorNoise
                    | Kind::Crackle
                    | Kind::Gendy
                    | Kind::Wavetable
            ) {
                0.3
            } else {
                1.0
            },
            cutoff: match kind {
                Kind::Reverb => 6000.0,
                Kind::DcBlock => 10.0,
                Kind::Lpg => 12000.0,
                Kind::Comb => 6000.0,
                _ => 800.0,
            },
            resonance: 0.7,
            time: match kind {
                Kind::Flanger => 0.003,
                Kind::Chorus => 0.02,
                Kind::Comb => 0.01,
                Kind::LineMotion => 1.0,
                _ => 0.3,
            },
            feedback: if matches!(kind, Kind::Picture | Kind::TextFx) {
                0.0
            } else if kind == Kind::Comb {
                0.7
            } else if kind == Kind::Chorus {
                0.0
            } else {
                0.3
            },
            mix: match kind {
                Kind::Comb | Kind::Modal | Kind::LineFilter | Kind::LineSpectrum => 1.0,
                Kind::Crossfade | Kind::Tremolo | Kind::Phaser | Kind::Flanger | Kind::Chorus => {
                    0.5
                }
                Kind::Snare => 0.6,
                _ => 0.35,
            },
            attack: if kind == Kind::Lpg { 0.002 } else { 0.02 },
            decay: match kind {
                Kind::Modal => 1.5,
                Kind::Kick => 0.5,
                Kind::Snare => 0.25,
                Kind::Hat => 0.12,
                Kind::Struck => 1.0,
                Kind::Plucked => 2.0,
                _ => 0.2,
            },
            sustain: 0.7,
            release: if kind == Kind::Reverb {
                2.0
            } else if kind == Kind::Lpg {
                0.18
            } else {
                0.4
            },
            drive: match kind {
                Kind::LineShape => 1.0,
                Kind::Kick => 1.5,
                _ => 3.0,
            },
            threshold: if kind == Kind::NoiseGate { 0.02 } else { 0.5 },
            bits: 6.0,
            value: if kind == Kind::Offset { 0.0 } else { 0.5 },
            wave: if kind == Kind::Synth {
                Wave::Saw
            } else {
                Wave::Sine
            },
            model: Default::default(),
            gate: if kind == Kind::Granular { 1.0 } else { 0.0 },
            clock: 0.0,
            reset: 0.0,
            position: if matches!(kind, Kind::Struck | Kind::Plucked | Kind::Bowed) {
                0.3
            } else {
                0.0
            },
            direction: 1.0,
            length: if kind == Kind::PianoRoll { 16.0 } else { 8.0 },
            width: 0.5,
            ratio: 2.0,
            swing: 0.0,
            operand: if matches!(kind, Kind::Mix | Kind::Crossfade) {
                0.0
            } else {
                1.0
            },
            select: 0.0,
            root: if matches!(kind, Kind::Keyboard | Kind::PianoRoll) {
                48.0
            } else {
                0.0
            },
            input_c: 0.0,
            input_d: 0.0,
            level_a: 1.0,
            level_b: 1.0,
            level_c: 1.0,
            level_d: 1.0,
            breathiness: if kind == Kind::Blown { 0.2 } else { 0.0 },
            trigger: 0.0,
            voicing: 1.0,
            formant: 1.0,
            phoneme: 0.0,
            y: 0.5,
            looping: if matches!(kind, Kind::Sampler | Kind::LineMotion) {
                0.0
            } else {
                1.0
            },
            note: 60.0,
            velocity: 1.0,
            pan: 0.0,
            semitones: 0.0,
            left_input: 0.0,
            right_input: 0.0,
            speed: 1.0,
            depth: match kind {
                Kind::Logistic => 0.9,
                Kind::Gendy => 0.1,
                _ => 0.6,
            },
            end_position: 1.0,
            grain_size: 0.08,
            density: 20.0,
            frame_rate: 12.0,
            freeze: 0.0,
            shift_x: 0.0,
            shift_y: 0.0,
            rotate: 0.0,
            brightness: match kind {
                Kind::Modal => 0.75,
                Kind::Snare | Kind::Hat => 0.5,
                Kind::Struck | Kind::Plucked | Kind::Bowed | Kind::Blown => 0.5,
                _ => 0.0,
            },
            contrast: 1.0,
            char_shift: 0.0,
            scroll: 0.0,
            scramble: 0.0,
            spread: 0.1,
            material: 0.0,
            modes: crate::resonator::default_modes(),
            data: None,
            drawn: None,
            waves: Default::default(),
            speech: "".into(),
            speech_pcm: None,
            roll: std::sync::Arc::new(crate::instruments::Roll::default()),
            step_rows: std::sync::Arc::new(Vec::new()),
            pattern: std::sync::Arc::new(crate::sequence::Pattern::default()),
        }
    }
}

pub fn parse(text: &str) -> Option<Module> {
    let mut lines = text.lines().filter(|s| !s.trim().is_empty());
    let name = lines.next()?.trim().to_uppercase();
    let kind = match name.as_str() {
        "OSC" | "OSCILLATOR" | "VCO" | "SINE" | "SIN" | "SAW" | "SAWTOOTH" | "SQUARE" | "PULSE" => {
            Kind::Osc
        }
        "NOISE" => Kind::Noise,
        "VCA" | "AMP" | "AMPLIFIER" => Kind::Vca,
        "LPF" | "LOWPASS" | "LOW PASS" => Kind::Lpf,
        "HPF" | "HIGHPASS" | "HIGH PASS" => Kind::Hpf,
        "DELAY" => Kind::Delay,
        "LFO" => Kind::Lfo,
        "ADSR" => Kind::Adsr,
        "MIX" | "MIXER" | "MIX4" => Kind::Mix,
        "OUT" | "OUTPUT" => Kind::Out,
        "BPF" | "BANDPASS" | "BAND PASS" => Kind::Bpf,
        "NOTCH" | "BANDSTOP" | "BAND STOP" => Kind::Notch,
        "DRIVE" | "OVERDRIVE" | "SATURATE" => Kind::Drive,
        "CLIP" | "CLIPPER" => Kind::Clip,
        "FOLD" | "WAVEFOLDER" => Kind::Fold,
        "RECTIFY" | "RECTIFIER" | "ABS" => Kind::Rectify,
        "SLEW" | "GLIDE" | "LAG" => Kind::Slew,
        "DC" | "CONST" | "CONSTANT" | "KNOB" | "FADER" | "SLIDER" | "TOGGLE" => Kind::Dc,
        "RING" | "RINGMOD" | "RING MOD" => Kind::Ring,
        "CRUSH" | "BITCRUSH" | "BITCRUSHER" => Kind::Crush,
        "HOLD" | "S&H" | "SAMPLE HOLD" | "SAMPLE & HOLD" => Kind::Hold,
        "CLOCK" | "CLK" => Kind::Clock,
        "INVERT" | "NEGATE" => Kind::Invert,
        "GAIN" | "ATTENUATE" => Kind::Gain,
        "STEPS" | "STEP SEQUENCER" | "SEQ" | "SEQUENCER" | "NOTE SEQUENCER" => Kind::Steps,
        "CURVE" | "FUNCTION" => Kind::Curve,
        "DIVIDER" | "DIV" => Kind::Divider,
        "MULTIPLIER" | "MULT" => Kind::Multiplier,
        "SWING" => Kind::Swing,
        "GATELENGTH" | "GATE LENGTH" => Kind::GateLength,
        "QUANTIZER" | "QUANT" => Kind::Quantizer,
        "MULTIPLY" | "MUL" => Kind::Multiply,
        "COMPARE" | "CMP" => Kind::Compare,
        "SWITCH" => Kind::Switch,
        "SCOPE" => Kind::Scope,
        "LPG" | "LOWPASSGATE" | "LOW PASS GATE" => Kind::Lpg,
        "APF" | "ALLPASS" | "ALLPASSFILTER" | "ALL PASS" => Kind::Apf,
        "COMB" | "RESONATOR" => Kind::Comb,
        "MODAL" | "RESONATOR BANK" | "KLANK" => Kind::Modal,
        "XFADE" | "CROSSFADE" | "CROSSFADER" => Kind::Crossfade,
        "FOLLOWER" | "ENVFOLLOW" | "ENVELOPE FOLLOWER" => Kind::Follower,
        "REDUCE" | "DOWNSAMPLE" | "DECIMATE" => Kind::Reduce,
        "RANDOM" | "RAND" => Kind::Random,
        "OFFSET" | "SCALE" | "BIAS" => Kind::Offset,
        "AUDIO FILE" => Kind::AudioFile,
        "SAMPLER" | "SAMPLE" => Kind::Sampler,
        "GRANULAR" | "GRAINS" => Kind::Granular,
        "PICTURE" | "IMAGE FX" | "LIVE IMAGE" | "VISUAL FEEDBACK" => Kind::Picture,
        "TEXT FX" | "TEXTFX" | "LIVE TEXT" | "WORDS" | "SCRAMBLE" => Kind::TextFx,
        "IMAGE FILE" => Kind::ImageFile,
        "TEXT" | "TEXT FILE" => Kind::TextFile,
        "BYTES" | "BINARY FILE" => Kind::ByteFile,
        "TTS" | "TEXT TO SPEECH" | "SPEECH" | "VOICE SYNTH" | "SPEECH SYNTHESIZER" => Kind::Tts,
        "CONVERT" | "CONVERTER" => Kind::Convert,
        "KEYBOARD" | "KEYS" | "KBD" => Kind::Keyboard,
        "PIANO ROLL" | "PIANOROLL" | "ROLL" => Kind::PianoRoll,
        "PAN" | "PANNER" => Kind::Pan,
        "TRANSPOSE" | "TRANSPOSER" => Kind::Transpose,
        "COMPRESSOR" | "COMP" => Kind::Compressor,
        "PHASER" | "PHASE SHIFTER" => Kind::Phaser,
        "FLANGER" | "FLANGE" => Kind::Flanger,
        "CHORUS" => Kind::Chorus,
        "REVERB" | "REVERBERATOR" => Kind::Reverb,
        "TREMOLO" | "TREM" => Kind::Tremolo,
        "NOISEGATE" | "NOISE GATE" => Kind::NoiseGate,
        "DCBLOCK" | "DC BLOCK" | "DC BLOCKER" => Kind::DcBlock,
        "MIN" | "MINIMUM" => Kind::Minimum,
        "MAX" | "MAXIMUM" => Kind::Maximum,
        "KICK" | "BASS DRUM" => Kind::Kick,
        "SNARE" | "SNARE DRUM" => Kind::Snare,
        "HAT" | "HIHAT" | "HI-HAT" => Kind::Hat,
        "SYNTH" | "SYNTH VOICE" => Kind::Synth,
        "COLOR NOISE" | "COLOUR NOISE" | "PINK NOISE" => Kind::ColorNoise,
        "DUST" => Kind::Dust,
        "CRACKLE" => Kind::Crackle,
        "LOGISTIC" | "LOGISTIC MAP" => Kind::Logistic,
        "LORENZ" => Kind::Lorenz,
        "GENDY" | "STOCHASTIC" => Kind::Gendy,
        "WAVETABLE" | "WAVE TABLE" => Kind::Wavetable,
        "STRUCK" | "STRUCK BAR" => Kind::Struck,
        "PLUCKED" | "PLUCK" => Kind::Plucked,
        "BOWED" | "BOW" => Kind::Bowed,
        "BLOWN" | "BLOW" => Kind::Blown,
        // Settings of drawn lines; a box with this name has no drawing and stays silent.
        "LINE WAVE" => Kind::LineWave,
        "LINE MOTION" => Kind::LineMotion,
        "LINE FILTER" => Kind::LineFilter,
        "LINE SHAPE" => Kind::LineShape,
        "LINE PARTIALS" => Kind::LinePartials,
        "LINE SPECTRUM" => Kind::LineSpectrum,
        "WRAP" | "WAVEWRAP" | "WAVE WRAPPER" => Kind::Wrap,
        _ => return None,
    };
    let mut m = Module::new(kind);
    m.wave = match name.as_str() {
        "SAW" | "SAWTOOTH" => Wave::Saw,
        "SQUARE" | "PULSE" => Wave::Square,
        _ => m.wave,
    };
    if kind == Kind::Steps
        && name != "NOTE SEQUENCER"
        && !text.lines().skip(1).any(|line| {
            let line = line.trim().to_uppercase().replace([':', '='], " ");
            line.starts_with("VALUES ")
                || (line.starts_with("MODE ") && line.trim() != "MODE GATES")
        })
    {
        let p = std::sync::Arc::make_mut(&mut m.pattern);
        p.gate_grid = true;
        p.values.fill(1.0);
        p.enabled.fill(false);
    }
    if name == "NOTE SEQUENCER" {
        std::sync::Arc::make_mut(&mut m.pattern).mode = crate::sequence::ValueMode::Notes;
    }
    let mut content = Vec::new();
    let mut roll_started = false;
    for line in lines {
        if kind == Kind::Tts && line.trim().to_uppercase().starts_with("SAY ") {
            m.speech = line.trim()[4..].to_owned().into();
            continue;
        }
        if matches!(kind, Kind::TextFile | Kind::TextFx | Kind::Tts) {
            let normalized = line.trim().replace([':', '='], " ");
            let mut parts = normalized.split_whitespace();
            let key = parts.next().unwrap_or("").to_uppercase();
            let numeric = parts.next().is_some_and(|v| {
                v.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%')
                    .parse::<f32>()
                    .is_ok()
            });
            let setting = kind
                .parameters()
                .iter()
                .any(|p| p.keys().contains(&key.as_str()));
            if !setting || !numeric {
                content.push(line);
                continue;
            }
        }
        let line = line.trim().to_uppercase().replace([':', '='], " ");
        if kind == Kind::PianoRoll
            && crate::instruments::parse_line(&line, &mut m.roll, &mut roll_started)
        {
            continue;
        }
        if kind == Kind::Steps && line.starts_with("ROW ") {
            if m.step_rows.len() < 7 {
                let mut row = [false; 32];
                for (i, v) in line.split_whitespace().skip(1).take(32).enumerate() {
                    row[i] = v == "1";
                }
                std::sync::Arc::make_mut(&mut m.step_rows).push(row);
            }
            continue;
        }
        if kind == Kind::Modal && crate::resonator::parse_line(&line, &mut m.modes) {
            continue;
        }
        if crate::sequence::parse_pattern_line(&line, &mut m) {
            continue;
        }
        if matches!(kind, Kind::Lpf | Kind::Hpf | Kind::Bpf | Kind::Notch) {
            if let Some(name) = line.strip_prefix("MODEL ") {
                m.model = crate::filters::Model::parse(name.trim()).unwrap_or_default();
                continue;
            }
        }
        match line.as_str() {
            "SINE" | "SIN" => {
                m.wave = Wave::Sine;
                continue;
            }
            "SAW" | "SAWTOOTH" => {
                m.wave = Wave::Saw;
                continue;
            }
            "SQUARE" | "PULSE" => {
                m.wave = Wave::Square;
                continue;
            }
            _ => {}
        }
        let tokens: Vec<_> = line.split_whitespace().collect();
        let key = tokens.first().copied().unwrap_or("");
        let numeric = tokens.iter().find_map(|s| {
            s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%')
                .parse::<f32>()
                .ok()
        });
        let Some(mut v) = numeric.filter(|v| v.is_finite()) else {
            continue;
        };
        if line.contains("KHZ") {
            v *= 1000.0;
        }
        if line.contains("MS") {
            v /= 1000.0;
        }
        if line.contains('%') {
            v /= 100.0;
        }
        match key {
            "AMP" | "AMPLITUDE" | "GAIN" => m.amplitude = v,
            "FREQ" | "FREQUENCY" => m.frequency = v.clamp(-20000.0, 20000.0),
            "CUTOFF" => m.cutoff = v.clamp(0.0, 20000.0),
            "Q" | "RESONANCE" => m.resonance = v.clamp(0.1, 100.0),
            "DEPTH" => m.depth = v.clamp(0.0, 1.0),
            "END" => m.end_position = v.clamp(0.0, 1.0),
            "GRAINSIZE" | "GRAIN" => m.grain_size = v.clamp(0.005, 0.5),
            "DENSITY" => {
                let range = Param::Density.edit_range(kind);
                m.density = v.clamp(*range.start(), *range.end());
            }
            "FRAMERATE" => m.frame_rate = v,
            "FREEZE" => m.freeze = v,
            "SHIFTX" => m.shift_x = v,
            "SHIFTY" => m.shift_y = v,
            "ROTATE" => m.rotate = v,
            "BRIGHTNESS" => {
                m.brightness = if kind == Kind::Modal {
                    v.clamp(0.0, 1.0)
                } else {
                    v
                }
            }
            "MATERIAL" => m.material = v.clamp(0.0, 1.0),
            "CONTRAST" => m.contrast = v,
            "CHARSHIFT" => m.char_shift = v,
            "SCROLL" => m.scroll = v,
            "SCRAMBLE" => m.scramble = v,
            "SPREAD" => m.spread = v.clamp(0.0, 1.0),
            "DRIVE" => m.drive = v,
            "THRESHOLD" | "THRESH" => {
                m.threshold = if kind == Kind::Compare {
                    v
                } else {
                    v.clamp(0.0001, 100.0)
                }
            }
            "BITS" => m.bits = v.clamp(1.0, 24.0),
            "VALUE" | "OFFSET" => m.value = v,
            "RATE" => m.frequency = v.clamp(-20000.0, 20000.0),
            "TIME" => m.time = v.clamp(0.000021, m.longest_time()),
            "FEEDBACK" | "FB" => m.feedback = v,
            "GATE" => m.gate = v,
            "CLOCK" => m.clock = v,
            "RESET" => m.reset = v,
            "POSITION" => m.position = v,
            "DIRECTION" => m.direction = v,
            "LENGTH" => m.length = v,
            "WIDTH" => m.width = v,
            "RATIO" => m.ratio = v,
            "SWING" => m.swing = v,
            "BINPUT" => m.operand = v,
            "SELECT" => m.select = v,
            "ROOT" => m.root = v,
            "CINPUT" => m.input_c = v,
            "DINPUT" => m.input_d = v,
            "LEVELA" => m.level_a = v,
            "LEVELB" => m.level_b = v,
            "LEVELC" => m.level_c = v,
            "LEVELD" => m.level_d = v,
            "BREATHINESS" => m.breathiness = v,
            "TRIGGER" | "TRIG" => m.trigger = v,
            "VOICING" => m.voicing = v,
            "FORMANT" => m.formant = v,
            "PHONEME" => m.phoneme = v,
            "Y" => m.y = v,
            "LOOP" => m.looping = v,
            "NOTE" => m.note = v,
            "VELOCITY" => m.velocity = v,
            "PAN" => m.pan = v,
            "SEMITONES" => m.semitones = v,
            "LEFT" => m.left_input = v,
            "RIGHT" => m.right_input = v,
            "SPEED" => m.speed = v,
            "BPM" => m.frequency = v / 60.0,
            "MIX" => m.mix = v.clamp(0.0, 1.0),
            "ATTACK" | "A" => m.attack = v.clamp(0.001, 10.0),
            "DECAY" | "D" => m.decay = v.clamp(0.001, 10.0),
            "SUSTAIN" | "S" => m.sustain = v.clamp(0.0, 1.0),
            "RELEASE" | "R" => m.release = v.clamp(0.001, 10.0),
            _ if line.contains("HZ") => {
                if matches!(
                    kind,
                    Kind::Lpf
                        | Kind::Hpf
                        | Kind::Bpf
                        | Kind::Notch
                        | Kind::Apf
                        | Kind::Lpg
                        | Kind::Comb
                ) {
                    m.cutoff = v.clamp(0.0, 20000.0);
                } else {
                    m.frequency = v.clamp(-20000.0, 20000.0);
                }
            }
            _ => {}
        }
    }
    if kind == Kind::Tts && !content.is_empty() {
        m.speech = content.join("\n").into();
    }
    if matches!(kind, Kind::TextFile | Kind::TextFx) {
        m.data = Some(crate::media::text_data(&content.join("\n")));
    }

    // Repair negative base rates from labels and older projects. Preserve
    // explicit audio-rate clock text; edit_range bounds the everyday controls.
    m.frequency = m.frequency.max(*Param::Frequency.edit_range(kind).start());
    Some(m)
}

/// Replace only the relevant parameter line; retain the user's other text and indentation.
pub fn set_parameter(text: &mut String, keys: &[&str], replacement: &str) {
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    let found = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, line)| {
            let upper = line.trim().to_uppercase();
            keys.iter().any(|k| {
                if *k == "HZ" {
                    upper.ends_with("HZ")
                } else {
                    upper == *k
                        || upper.starts_with(&format!("{k} "))
                        || upper.starts_with(&format!("{k}:"))
                        || upper.starts_with(&format!("{k}="))
                }
            })
        })
        .map(|(i, _)| i);
    if let Some(i) = found {
        let indent: String = lines[i].chars().take_while(|c| c.is_whitespace()).collect();
        lines[i] = format!("{indent}{replacement}");
    } else {
        lines.push(replacement.into());
    }
    *text = lines.join("\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oscillator_names_and_gate_grid_preserve_value_sequences() {
        for (name, wave) in [
            ("sine", Wave::Sine),
            ("saw", Wave::Saw),
            ("square", Wave::Square),
        ] {
            let m = parse(name).unwrap();
            assert_eq!(m.kind, Kind::Osc);
            assert_eq!(m.wave, wave);
        }
        let m = parse("step sequencer\nGATES 1 0 1 0").unwrap();
        assert!(m.pattern.gate_grid);
        assert_eq!(m.length, 4.0);
        assert!(m.pattern.enabled[0] && !m.pattern.enabled[1]);
        let m = parse("STEPS\nMODE NOTES\nVALUES C3 E3 G3").unwrap();
        assert!(!m.pattern.gate_grid);
        assert!(m.pattern.enabled[0]);
        assert_eq!(m.pattern.mode, crate::sequence::ValueMode::Notes);
    }
    #[test]
    fn aliases_and_values() {
        for s in ["LPF", "LOWPASS", "low pass"] {
            assert_eq!(parse(s).unwrap().kind, Kind::Lpf);
        }
        for s in ["OSC", "OSCILLATOR", "VCO"] {
            assert_eq!(parse(s).unwrap().kind, Kind::Osc);
        }
        for s in ["VCA", "AMP", "AMPLIFIER"] {
            assert_eq!(parse(s).unwrap().kind, Kind::Vca);
        }
        let m = parse("LPF\n1.2 kHz\nQ 0.7").unwrap();
        assert_eq!(m.cutoff, 1200.0);
        assert_eq!(m.resonance, 0.7);
        assert_eq!(parse("OSC\n220Hz\nSAW").unwrap().wave, Wave::Saw);
        assert!(parse("IDEA\nOSC").is_none());
    }
    #[test]
    fn malformed_parameters_are_safe() {
        let m = parse("DELAY\nTIME 500 ms\nFB 900\nMIX NaN").unwrap();
        assert_eq!(m.time, 0.5);
        assert_eq!(m.feedback, 900.0);
        assert_eq!(m.mix, 0.35);
    }
    #[test]
    fn formatting_is_preserved() {
        let mut text = "OSC\n  220 Hz\nSAW\nmy note".to_owned();
        set_parameter(&mut text, &["HZ"], "440 Hz");
        assert_eq!(text, "OSC\n  440 Hz\nSAW\nmy note");
    }
}
