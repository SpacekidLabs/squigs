//! One source of truth for the module drawer, in-app cheatsheet, and reference file.
use crate::parser::Kind;

pub struct Entry {
    pub code: &'static str,
    pub kind: Kind,
    pub category: &'static str,
    pub description: &'static str,
    pub example: &'static str,
    pub parameters: &'static str,
    pub aliases: &'static str,
}
impl Entry {
    pub fn matches(&self, query: &str) -> bool {
        let haystack = format!(
            "{} {} {} {} {}",
            self.code,
            self.category,
            self.description,
            self.aliases,
            self.kind.name()
        )
        .to_lowercase();
        query
            .split_whitespace()
            .all(|word| haystack.contains(&word.to_lowercase()))
    }
}

pub const CATEGORIES: &[&str] = &[
    "Sequencing & timing",
    "Math & inspection",
    "Sources",
    "Filters",
    "Shaping & effects",
    "Control & movement",
    "Utilities & output",
];
pub const MODULES: &[Entry] = &[
    Entry {
        code: "MODAL", kind: Kind::Modal, category: "Filters",
        description: "Draw eight resonances to turn noise, samples or speech into bells and imaginary materials. Drag peaks to tune and balance; Shift-drag for individual decay.",
        example: "MODAL\nFREQ 240\nMATERIAL 0.65\nBRIGHTNESS 0.85\nDECAY 1.5 s\nMIX 1\nGAIN 4",
        parameters: "Frequency 20–4000 Hz; Material 0–1 stretches mode ratios toward metal; Brightness 0–1 opens upper modes; Decay 0.02–10 s (60 dB ring time), multiplied by each mode's 0.1–4 decay. Mix; Reset clears ringing on a rising edge; Gain. Eight mono modes; PARTIAL index ratio level decay. Requires an input. Modes above 45% of sample rate are muted.",
        aliases: "RESONATOR BANK, KLANK",
    },
    Entry { code: "PICTURE", kind: Kind::Picture, category: "Sources", description: "A live picture: shift, rotate, recolor and feed the result back. Drop an image or connect whole picture/text media. Brightness/RGB scan outputs drive any signal input.", example: "PICTURE\nFRAMERATE 12\nFEEDBACK 0.35\nROTATE 2", parameters: "Frame rate 0.25–30 updates/s; Shift X/Y wrap; Rotation degrees; Brightness ±1; Contrast 0–4; Feedback 0–1 blends the previous result before transforming. Position/Y scan; Speed; Freeze; Reset; Gain. Up to 64×64 pixels. Text input becomes a colored character-bit pattern. Whole-media cables ignore scalar amount/offset.", aliases: "IMAGE FX, LIVE IMAGE, VISUAL FEEDBACK" },
    Entry { code: "TEXT FX", kind: Kind::TextFx, category: "Sources", description: "Live text: shift characters, scroll, scramble and feed the result back. Pictures become brightness-mapped characters; normalized and raw character outputs drive sound.", example: "TEXT FX\nhello strange world\nFRAMERATE 4\nCHARSHIFT 1\nFEEDBACK 0.5", parameters: "Frame rate 0.25–30 updates/s; Character shift ±95; Scroll ±256; Scramble 0–1; Feedback 0–1 chooses previous-result characters. Position/Speed scan; Freeze; Reset; Gain. Up to 256 Unicode characters. Whole-media input replaces local words. Main is code/127 clamped 0–1; Raw is Unicode. Full live text-to-speech is not supported; use numeric vowel modulation.", aliases: "TEXTFX, LIVE TEXT, WORDS, SCRAMBLE" },
    Entry {
        code: "SYNTH",
        kind: Kind::Synth,
        category: "Sources",
        description: "A whole voice: oscillator, filter and envelope. Drop KEYBOARD Pitch and Gate on it.",
        example: "SYNTH\nSAW\nCUTOFF 400\nQ 2\nDEPTH 0.5\nATTACK 5 ms\nDECAY 200 ms\nSUSTAIN 0.7\nRELEASE 300 ms",
        parameters: "SINE, SAW or SQUARE; Width of the square. Pitch cables land on Frequency, gates on Gate. Cutoff and Q of a 24 dB ladder filter; Depth 0–1 is how far the envelope opens it (6 octaves). Attack, Decay, Sustain, Release; Velocity; Gain.",
        aliases: "SYNTH VOICE",
    },
    Entry {
        code: "WAVETABLE",
        kind: Kind::Wavetable,
        category: "Sources",
        description: "Morph through waves: freehand lines cabled into it, or an audio file dropped on it.",
        example: "WAVETABLE\n220 Hz\nPOSITION 0",
        parameters: "Position 0–1 moves through the waves, at audio rate if you like; Frequency; Gain. Lines count from left to right; a file is read in frames of 2048 samples, a short one as a single cycle; up to 64 waves, files before lines. Without any: sine, triangle, saw, square.",
        aliases: "WAVE TABLE",
    },
    Entry {
        code: "STRUCK",
        kind: Kind::Struck,
        category: "Sources",
        description: "A bar hit by a hammer. RESONATOR BANK is the same idea without the hammer.",
        example: "STRUCK\n220 Hz\nDECAY 1 s\nBRIGHTNESS 0.5",
        parameters: "Trigger strikes, at Velocity. Frequency, Decay; Position from the end (0) to the middle (1); Brightness: hardness of the hammer; Material from wood (0) to metal (1); Gain. Sound into the body rings it too.",
        aliases: "STRUCK BAR",
    },
    Entry {
        code: "PLUCKED",
        kind: Kind::Plucked,
        category: "Sources",
        description: "A plucked string.",
        example: "PLUCKED\n220 Hz\nDECAY 2 s\nBRIGHTNESS 0.5",
        parameters: "Trigger plucks, at Velocity. Frequency, Decay; Position of the finger; Brightness; Gain. Sound into the body shakes the string.",
        aliases: "PLUCK",
    },
    Entry {
        code: "BOWED",
        kind: Kind::Bowed,
        category: "Sources",
        description: "A bowed string: it sounds as long as Gate is up.",
        example: "BOWED\n220 Hz\nDEPTH 0.6\nATTACK 60 ms\nRELEASE 200 ms",
        parameters: "Gate moves the bow, Velocity how fast; Depth is its pressure; Position from the bridge; Frequency, Brightness; Attack, Release; Gain. Sound into the body moves the bow.",
        aliases: "BOW",
    },
    Entry {
        code: "BLOWN",
        kind: Kind::Blown,
        category: "Sources",
        description: "A pipe with a reed: it sounds as long as Gate is up.",
        example: "BLOWN\n220 Hz\nBREATHINESS 0.2\nATTACK 40 ms\nRELEASE 150 ms",
        parameters: "Gate blows, Velocity how hard; Breathiness; Frequency; Brightness: how hard the reed is pressed; Attack, Release; Gain. Sound into the body is breath too.",
        aliases: "BLOW",
    },
    Entry {
        code: "KICK",
        kind: Kind::Kick,
        category: "Sources",
        description: "A bass drum. Send it a trigger or gate and it sounds.",
        example: "KICK\nFREQ 50\nDECAY 500 ms\nDEPTH 0.6\nDRIVE 1.5",
        parameters: "Body or Trigger: a rising edge through 0.5 strikes; Velocity 0–1 is read then. Frequency is where the pitch ends, Depth 0–1 how far it falls; Decay to −60 dB; Drive; Gain.",
        aliases: "BASS DRUM",
    },
    Entry {
        code: "SNARE",
        kind: Kind::Snare,
        category: "Sources",
        description: "A snare drum: two tones and a burst of wires.",
        example: "SNARE\nFREQ 180\nDECAY 250 ms\nMIX 0.6\nBRIGHTNESS 0.5",
        parameters: "Body or Trigger strikes; Velocity. Frequency and Decay; Mix from tone (0) to wires (1); Brightness 0–1 of the wires; Gain.",
        aliases: "SNARE DRUM",
    },
    Entry {
        code: "HAT",
        kind: Kind::Hat,
        category: "Sources",
        description: "A hi-hat. A short Decay is closed, a long one open.",
        example: "HAT\nFREQ 400\nDECAY 120 ms\nBRIGHTNESS 0.5",
        parameters: "Body or Trigger strikes; Velocity. Frequency of the metal, Decay, Brightness 0–1; Gain.",
        aliases: "HIHAT, HI-HAT",
    },
    Entry {
        code: "COLOR NOISE",
        kind: Kind::ColorNoise,
        category: "Sources",
        description: "Noise from dark to bright: brown, pink, white.",
        example: "COLOR NOISE\nBRIGHTNESS 0",
        parameters: "Brightness −1 brown · 0 pink · 1 white, and everything between; Frequency new values per second; Gain.",
        aliases: "COLOUR NOISE, PINK NOISE",
    },
    Entry {
        code: "DUST",
        kind: Kind::Dust,
        category: "Sources",
        description: "Single impulses at random moments. Its Trigger output strikes things.",
        example: "DUST\nDENSITY 20",
        parameters: "Density: impulses per second, 0–5000. Out gives impulses of random height, Trigger 1 ms pulses.",
        aliases: "—",
    },
    Entry {
        code: "CRACKLE",
        kind: Kind::Crackle,
        category: "Sources",
        description: "A chaotic map that hisses, then crackles.",
        example: "CRACKLE\n8000 Hz\nDEPTH 0.6",
        parameters: "Frequency: steps per second; Depth 0–1 from calm to violent; Gain.",
        aliases: "—",
    },
    Entry {
        code: "LOGISTIC",
        kind: Kind::Logistic,
        category: "Modulation & control",
        description: "The logistic map: one value, then two, four and chaos.",
        example: "LOGISTIC\n8 Hz\nDEPTH 0.9",
        parameters: "Frequency: steps per second, up to audio rate; Depth 0–1 from settled to chaotic; Gain. Output −1…1.",
        aliases: "LOGISTIC MAP",
    },
    Entry {
        code: "LORENZ",
        kind: Kind::Lorenz,
        category: "Modulation & control",
        description: "Two loops and no telling when it changes sides. Three related outputs.",
        example: "LORENZ\n1 Hz\nDEPTH 0.6",
        parameters: "Frequency: turns per second, about, up to audio rate; Depth 0–1 how wild; Gain. Outputs X, Y and Z, about −1…1.",
        aliases: "—",
    },
    Entry {
        code: "GENDY",
        kind: Kind::Gendy,
        category: "Sources",
        description: "A wave whose corners wander: stochastic synthesis after Xenakis.",
        example: "GENDY\n110 Hz\nDEPTH 0.1\nSPREAD 0.2",
        parameters: "Frequency; Depth 0–1 how far heights step each time round; Spread 0–1 how far distances step (pitch wanders); Gain.",
        aliases: "STOCHASTIC",
    },
    Entry { code: "SAMPLER", kind: Kind::Sampler, category: "Sources", description: "Drop audio onto this module. Trigger a one-shot or loop a sample region with pitch and reverse playback.", example: "SAMPLER\nLOOP 0\nSPEED 1\nGAIN 0.7", parameters: "Trigger / Reset restart; Position sets sample start; End sets region end; Speed signed; Semitones ±48; Loop; Gain. End pulses at region boundaries. With Trigger patched, waits for an edge.", aliases: "SAMPLE" },
    Entry { code: "GRANULAR", kind: Kind::Granular, category: "Sources", description: "Drop audio onto this module. Overlap windowed grains for clouds, frozen textures and independent pitch and scan speed.", example: "GRANULAR\nGRAINSIZE 80 ms\nDENSITY 20\nSPREAD 0.1\nSPEED 0.25\nGAIN 0.7", parameters: "Position; Speed scans independently of Semitones; Grain size 5–500 ms; Density 1–100 grains/s; Spread 0–1; Gate stops new grains; Trigger / Reset restart; Loop; Gain. Up to 32 grains, mono.", aliases: "GRAINS" },
    Entry { code: "KNOB", kind: Kind::Dc, category: "Control & movement", description: "Rotary control. Patch Out to any parameter; set cable amount and offset for its range.", example: "KNOB\nVALUE 0.5", parameters: "Value 0–1. Connect to a blue parameter input.", aliases: "SLIDER" },
    Entry { code: "FADER", kind: Kind::Dc, category: "Control & movement", description: "Vertical fader. Patch Out to any parameter; set cable amount and offset for its range.", example: "FADER\nVALUE 0.5", parameters: "Value 0–1. Connect to a blue parameter input.", aliases: "SLIDER" },
    Entry { code: "TOGGLE", kind: Kind::Dc, category: "Control & movement", description: "On/off toggle. Patch Out to any parameter; set cable amount and offset for its range.", example: "TOGGLE\nVALUE 0.5", parameters: "Value 0–1. Connect to a blue parameter input.", aliases: "SLIDER" },
    Entry {
        code: "PHASER",
        kind: Kind::Phaser,
        category: "Shaping & effects",
        description: "Four swept all-pass stages create moving notches when mixed with dry audio.",
        example: "PHASER\nRATE 0.2\nDEPTH 0.6\nCUTOFF 800\nFEEDBACK 0.3\nMIX 0.5",
        parameters: "Rate Hz; Depth 0–1 sweeps up to ±3 octaves around Cutoff. Signed Feedback bounded to ±0.95; Mix and Gain. Mono.",
        aliases: "PHASE SHIFTER",
    },
    Entry {
        code: "FLANGER",
        kind: Kind::Flanger,
        category: "Shaping & effects",
        description: "A short modulated delay creates sweeping comb-filter coloration.",
        example: "FLANGER\nRATE 0.2\nTIME 3 ms\nDEPTH 0.6\nFEEDBACK 0.3\nMIX 0.5",
        parameters: "Rate Hz; Time 0.1–20 ms center delay; Depth 0–1; signed Feedback bounded to ±0.95; Mix and Gain. Mono.",
        aliases: "FLANGE",
    },
    Entry {
        code: "CHORUS",
        kind: Kind::Chorus,
        category: "Shaping & effects",
        description: "Three offset modulated delay voices thicken a mono signal.",
        example: "CHORUS\nRATE 0.8\nTIME 20 ms\nDEPTH 0.6\nFEEDBACK 0\nMIX 0.5",
        parameters: "Rate Hz; Time 5–50 ms center delay; Depth 0–1; signed Feedback bounded to ±0.95; Mix and Gain. Mono; use PAN for placement.",
        aliases: "—",
    },
    Entry {
        code: "REVERB",
        kind: Kind::Reverb,
        category: "Shaping & effects",
        description: "Damped parallel combs and all-pass diffusion create a reverberant tail.",
        example: "REVERB\nRELEASE 2 s\nCUTOFF 6000\nMIX 0.35",
        parameters: "Release 0.05–10 s is nominal low-frequency 60 dB decay time. Cutoff damps high frequencies; Mix and Gain. Mono algorithmic reverb.",
        aliases: "REVERBERATOR",
    },

    Entry {
        code: "TREMOLO",
        kind: Kind::Tremolo,
        category: "Shaping & effects",
        description: "Sine-wave amplitude modulation for pulsing textures.",
        example: "TREMOLO\nRATE 4\nMIX 0.75",
        parameters: "Rate in Hz (signed); Mix is depth, 0 dry and 1 full modulation; signed Gain.",
        aliases: "TREM",
    },
    Entry {
        code: "NOISEGATE",
        kind: Kind::NoiseGate,
        category: "Shaping & effects",
        description: "Attenuate quiet signals with a peak detector and smooth opening and closing.",
        example: "NOISEGATE\nTHRESHOLD 0.02\nATTACK 2 ms\nRELEASE 100 ms",
        parameters: "Threshold is linear amplitude. Attack opens the gate; Release controls detector decay and closing. No lookahead.",
        aliases: "NOISE GATE",
    },
    Entry {
        code: "DCBLOCK",
        kind: Kind::DcBlock,
        category: "Filters",
        description: "Remove constant offsets inside a patch or feedback loop.",
        example: "DCBLOCK\nCUTOFF 10 Hz",
        parameters: "Cutoff sets the one-pole DC removal rate (minimum 1 Hz). Low frequencies are attenuated too.",
        aliases: "DC BLOCK, DC BLOCKER",
    },
    Entry {
        code: "MIN",
        kind: Kind::Minimum,
        category: "Math & inspection",
        description: "Output the smaller of body input A and B input each sample.",
        example: "MIN\nBINPUT 0.5",
        parameters: "B input accepts a constant or a cable; useful for upper bounds and intersecting control curves.",
        aliases: "MINIMUM",
    },
    Entry {
        code: "MAX",
        kind: Kind::Maximum,
        category: "Math & inspection",
        description: "Output the larger of body input A and B input each sample.",
        example: "MAX\nBINPUT 0",
        parameters: "B input accepts a constant or a cable; useful for lower bounds and combining envelopes.",
        aliases: "MAXIMUM",
    },
    Entry {
        code: "WRAP",
        kind: Kind::Wrap,
        category: "Shaping & effects",
        description: "Wrap an overdriven signal into a repeating bipolar range for sharp digital harmonics.",
        example: "WRAP\nDRIVE 2\nGAIN 0.5",
        parameters: "Output = wrap(input × Drive, −1…1) × Gain; upper endpoint wraps to −1. 4× oversampled; delays by 3.7 samples.",
        aliases: "WAVEWRAP, WAVE WRAPPER",
    },

    Entry { code:"KEYBOARD",kind:Kind::Keyboard,category:"Sequencing & timing",description:"Playable two-octave monophonic keyboard. Hold mouse keys or select and play A W S E D F T G Y H U J K O L P ;. Last pressed key wins.",example:"KEYBOARD\nROOT 48\nVELOCITY 0.8",parameters:"Pitch Hz, Gate, Trigger, Velocity and Raw MIDI outputs. Root sets the displayed octave; Note/Gate allow signal control. Press Play; typing in text fields never plays notes.",aliases:"KEYS, KBD" },
    Entry { code:"PIANO ROLL",kind:Kind::PianoRoll,category:"Sequencing & timing",description:"Eight-voice piano roll with editable lengths, velocities and rests. Each voice has independent pitch, gate, trigger and velocity outputs.",example:"PIANO ROLL\nRATE 4\nLENGTH 16\nROOT 48",parameters:"Click to add; drag to move; drag right edge to resize; Shift-drag changes velocity; Option/Alt-click erases. Clock advances one column, Reset restarts, Position scans the grid. Rate is columns/second; Root scrolls pitch view. Transpose buttons shift by ±1 or ±12 semitones; Semitones accepts modulation (±48). V1–V8 each expose Hz / Gate / Trig / Vel. Sustained notes keep their voice; notes beyond eight wait for a free voice. Legacy Pitch Hz / Gate / Trigger / Velocity / Raw MIDI outputs keep latest-note priority; Phase / End are shared.",aliases:"PIANOROLL, ROLL" },
    Entry { code:"PAN",kind:Kind::Pan,category:"Utilities & output",description:"Constant-power stereo panning: −1 left, 0 center, +1 right. Drag the canvas slider.",example:"PAN\nPAN 0\nGAIN 1",parameters:"Pan and Gain accept modulation. Stereo output to OUT preserves both channels. Left/Right outputs can be processed separately, then patched to OUT Left input / Right input. Other module bodies consume a mono downmix.",aliases:"PANNER" },
    Entry { code:"TRANSPOSE",kind:Kind::Transpose,category:"Sequencing & timing",description:"Transpose an incoming pitch in Hz by a semitone interval; +12 is one octave up.",example:"TRANSPOSE\nSEMITONES 12",parameters:"Semitones −48…48; fractional values allow fine tuning. This transforms control pitch, not recorded audio.",aliases:"TRANSPOSER" },
    Entry { code:"COMPRESSOR",kind:Kind::Compressor,category:"Shaping & effects",description:"Peak-envelope compressor with attack, release, ratio and makeup gain.",example:"COMPRESSOR\nTHRESHOLD 0.25\nRATIO 4\nATTACK 10 ms\nRELEASE 150 ms",parameters:"Threshold is linear amplitude (0.25 ≈ −12 dBFS), Ratio 1…64, Attack/Release seconds, Gain is makeup gain. Level output is the applied gain reduction factor (1 = unchanged). No lookahead; transients can pass.",aliases:"COMP" },
    Entry { code:"TEXT",kind:Kind::TextFile,category:"Sources",description:"Readable text with a Unicode output; connect its body output to TTS for speech.",example:"TEXT\nHello, this is Squigs.",parameters:"Position 0–1, Speed, Loop, Reset, Gain. Text is all non-parameter lines after TEXT.",aliases:"TEXT FILE" },
    Entry { code:"TTS",kind:Kind::Tts,category:"Sources",description:"Local Fred speech from text, or an audio-rate vowel/formant synthesizer from signals.",example:"TTS",parameters:"Trigger (rising edge restarts one-shot speech), Frequency (120 = original speech pitch), Speed, Vowel index, Formant shift, Voicing, Breathiness, Loop, Reset, Gain. Formant controls apply in numeric vowel mode.",aliases:"TEXT TO SPEECH, SPEECH, VOICE SYNTH, SPEECH SYNTHESIZER" },
    Entry { code:"CONVERT",kind:Kind::Convert,category:"Utilities & output",description:"An explicit, reusable scalar conversion.",example:"CONVERT\nSELECT 2",parameters:"Select 0 direct, 1 bipolar, 2 MIDI note to Hz, 3 gate threshold, 4 normalized vowel index. Gain scales output.",aliases:"CONVERTER" },
    Entry {
        code: "LPG",
        kind: Kind::Lpg,
        category: "Filters",
        description: "A low-pass gate: opening brightens and amplifies the input, then rings down.",
        example: "LPG\nGATE 0\nCUTOFF 12000 Hz\nATTACK 2 ms\nRELEASE 180 ms",
        parameters: "Gate 0–1; Cutoff at full opening; Attack / Release time constants; signed Gain. Patch a clock or envelope to Gate.",
        aliases: "LOWPASSGATE, LOW PASS GATE",
    },
    Entry {
        code: "APF",
        kind: Kind::Apf,
        category: "Filters",
        description: "Shift phase without changing steady-state magnitude; mix with dry audio for phase cancellation.",
        example: "APF\nCUTOFF 1000 Hz",
        parameters: "Cutoff 1–20,000 Hz sets the −90° point of a first-order all-pass. Modulate it for moving phase.",
        aliases: "ALLPASS, ALLPASSFILTER, ALL PASS",
    },
    Entry {
        code: "COMB",
        kind: Kind::Comb,
        category: "Filters",
        description: "A tuned feedback delay with damping for resonant strings and metallic echoes.",
        example: "COMB\nTIME 10 ms\nFEEDBACK 0.7\nCUTOFF 6000 Hz\nMIX 1",
        parameters: "Time 1 sample–2 s (pitch roughly 1 / Time); signed Feedback; Cutoff damps repeats; Mix 0–1. Feedback is uncapped.",
        aliases: "RESONATOR",
    },
    Entry {
        code: "XFADE",
        kind: Kind::Crossfade,
        category: "Utilities & output",
        description: "Continuously blend body input A with the B parameter signal.",
        example: "XFADE\nBINPUT 0\nMIX 0.5\nGAIN 1",
        parameters: "Mix 0 → A, 1 → B, 0.5 → equal linear blend; signed master Gain. B input base defaults to zero.",
        aliases: "CROSSFADE, CROSSFADER",
    },
    Entry {
        code: "FOLLOWER",
        kind: Kind::Follower,
        category: "Control & movement",
        description: "Extract a smooth envelope from audio to move another parameter.",
        example: "FOLLOWER\nATTACK 10 ms\nRELEASE 150 ms\nGAIN 1",
        parameters: "Rectified input; separate Attack / Release time constants; signed Gain. No gate is needed.",
        aliases: "ENVFOLLOW, ENVELOPE FOLLOWER",
    },
    Entry {
        code: "REDUCE",
        kind: Kind::Reduce,
        category: "Shaping & effects",
        description: "Hold audio samples at a lower rate for crunchy digital aliasing.",
        example: "REDUCE\nRATE 4000 Hz\nGAIN 1",
        parameters: "Absolute Rate 0–20,000 Hz; zero freezes the last sample. Signed Gain. Pair with CRUSH for bit and rate reduction.",
        aliases: "DOWNSAMPLE, DECIMATE",
    },
    Entry {
        code: "RANDOM",
        kind: Kind::Random,
        category: "Sources",
        description: "Stepped random bipolar voltage from an internal clock; each module has its own sequence.",
        example: "RANDOM\nRATE 2 Hz\nGAIN 1",
        parameters: "Absolute Rate 0–20,000 Hz; zero holds the last value. Output −1…1 × Gain; starts with a fresh value.",
        aliases: "RAND",
    },
    Entry {
        code: "OFFSET",
        kind: Kind::Offset,
        category: "Utilities & output",
        description: "Scale and shift any signal, including turning bipolar motion into unipolar control.",
        example: "OFFSET\nGAIN 0.5\nVALUE 0.5",
        parameters: "Output = body input × signed Gain + Value. Default OFFSET alone is unity gain with zero offset.",
        aliases: "SCALE, BIAS",
    },

    Entry {
        code: "STEPS",
        kind: Kind::Steps,
        category: "Sequencing & timing",
        description: "Fill step boxes to create a rhythm; Gate, Trigger, Phase and End outputs.",
        example: "STEPS\nGATES 1 0 0 0 1 0 0 0",
        parameters: "Clock, Reset, Position, Direction, Length 1–32, Width; per-step probability, ratchets and glide",
        aliases: "SEQ, SEQUENCER, STEP SEQUENCER, NOTE SEQUENCER",
    },
    Entry {
        code: "CURVE",
        kind: Kind::Curve,
        category: "Sequencing & timing",
        description: "Draw a looping function or scrub its Position with any signal.",
        example: "CURVE\nFREQ 0.25\nPOINTS 0 0.5 1 0.5 0 -0.5 -1 -0.5",
        parameters: "Frequency, Reset, Position, Gain; 2–256 drawable points",
        aliases: "FUNCTION",
    },
    Entry {
        code: "DIVIDER",
        kind: Kind::Divider,
        category: "Sequencing & timing",
        description: "One pulse every N incoming clock edges, starting on the first edge.",
        example: "DIVIDER\nRATIO 4",
        parameters: "Ratio 1–64, Reset, gate Width; internal rate when body is unpatched",
        aliases: "DIV",
    },
    Entry {
        code: "MULTIPLIER",
        kind: Kind::Multiplier,
        category: "Sequencing & timing",
        description: "Fill each measured clock interval with evenly spaced pulses.",
        example: "MULTIPLIER\nRATIO 2",
        parameters: "Ratio 1–64; learns external period after two rising edges; internal rate otherwise",
        aliases: "MULT",
    },
    Entry {
        code: "SWING",
        kind: Kind::Swing,
        category: "Sequencing & timing",
        description: "Delay every other clock edge by part of its interval.",
        example: "SWING\nSWING 0.25",
        parameters: "Swing 0–0.95 of an interval; Reset and gate Width",
        aliases: "—",
    },
    Entry {
        code: "GATELENGTH",
        kind: Kind::GateLength,
        category: "Sequencing & timing",
        description: "Turn a rising edge into a gate of a chosen duration.",
        example: "GATELENGTH\nTIME 80 ms",
        parameters: "Time 1 sample–2 s, Reset; retriggers restart the gate",
        aliases: "GATE LENGTH",
    },
    Entry {
        code: "QUANTIZER",
        kind: Kind::Quantizer,
        category: "Math & inspection",
        description: "Snap pitch to chromatic, major, minor or pentatonic notes.",
        example: "QUANTIZER\nMODE HZ\nSCALE MINOR\nROOT 0",
        parameters: "Hz → Hz; Notes means MIDI → Hz; Raw means MIDI → MIDI; Root in semitones",
        aliases: "QUANT",
    },
    Entry {
        code: "MULTIPLY",
        kind: Kind::Multiply,
        category: "Math & inspection",
        description: "Multiply the body input by the B parameter signal.",
        example: "MULTIPLY\nBINPUT 1",
        parameters: "A at body × B input; use Replace base on the B cable for pure multiplication",
        aliases: "MUL",
    },
    Entry {
        code: "COMPARE",
        kind: Kind::Compare,
        category: "Math & inspection",
        description: "Output 1 when the body input is at or above Threshold; otherwise 0.",
        example: "COMPARE\nTHRESHOLD 0",
        parameters: "Signed Threshold; audio-rate comparison",
        aliases: "CMP",
    },
    Entry {
        code: "SWITCH",
        kind: Kind::Switch,
        category: "Math & inspection",
        description: "Choose the body input A or parameter input B.",
        example: "SWITCH\nBINPUT 0\nSELECT 0",
        parameters: "Select below 0.5 → A; at or above 0.5 → B",
        aliases: "—",
    },
    Entry {
        code: "SCOPE",
        kind: Kind::Scope,
        category: "Math & inspection",
        description: "See a signal directly on the canvas; output passes it through unchanged.",
        example: "SCOPE",
        parameters: "Autoscaled trace; inspector offers Fast / Audio / Motion / Slow capture",
        aliases: "—",
    },

    Entry {
        code: "OSC",
        kind: Kind::Osc,
        category: "Sources",
        description: "The voice: sine, saw, or square waves.",
        example: "OSC\n220 Hz\nSAW",
        parameters: "±20,000 Hz · SINE / SAW / SQUARE · signed AMP",
        aliases: "OSCILLATOR, VCO, SINE, SAW, SQUARE",
    },
    Entry {
        code: "NOISE",
        kind: Kind::Noise,
        category: "Sources",
        description: "White noise for hiss, percussion, and random motion.",
        example: "NOISE\nAMP 0.3",
        parameters: "signed AMP",
        aliases: "—",
    },
    Entry {
        code: "LPF",
        kind: Kind::Lpf,
        category: "Filters",
        description: "Let the lows through; soften the bright edges.",
        example: "LPF\n800 Hz\nQ 0.7",
        parameters: "0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20",
        aliases: "LOWPASS, LOW PASS",
    },
    Entry {
        code: "HPF",
        kind: Kind::Hpf,
        category: "Filters",
        description: "Let the highs through; remove low rumble.",
        example: "HPF\n400 Hz\nQ 0.7",
        parameters: "0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20",
        aliases: "HIGHPASS, HIGH PASS",
    },
    Entry {
        code: "BPF",
        kind: Kind::Bpf,
        category: "Filters",
        description: "Keep a band around the center frequency.",
        example: "BPF\n1200 Hz\nQ 2",
        parameters: "0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20",
        aliases: "BANDPASS, BAND PASS",
    },
    Entry {
        code: "NOTCH",
        kind: Kind::Notch,
        category: "Filters",
        description: "Cut a band out of the signal.",
        example: "NOTCH\n1000 Hz\nQ 2",
        parameters: "0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20",
        aliases: "BANDSTOP, BAND STOP",
    },
    Entry {
        code: "DELAY",
        kind: Kind::Delay,
        category: "Shaping & effects",
        description: "Echoes with a little memory.",
        example: "DELAY\nTIME 300 ms\nFEEDBACK 0.35\nMIX 0.4",
        parameters: "TIME one sample–2 s · signed FEEDBACK · MIX 0–1",
        aliases: "—",
    },
    Entry {
        code: "DRIVE",
        kind: Kind::Drive,
        category: "Shaping & effects",
        description: "Soft saturation for warmth and grit.",
        example: "DRIVE\nDRIVE 3\nGAIN 0.5",
        parameters: "signed DRIVE · signed GAIN · 4× oversampled, 3.7 samples delay",
        aliases: "OVERDRIVE, SATURATE",
    },
    Entry {
        code: "CLIP",
        kind: Kind::Clip,
        category: "Shaping & effects",
        description: "Chop peaks at an adjustable threshold.",
        example: "CLIP\nTHRESHOLD 0.2",
        parameters: "THRESHOLD 0.0001–100 · signed GAIN · 4× oversampled, 3.7 samples delay",
        aliases: "CLIPPER",
    },
    Entry {
        code: "FOLD",
        kind: Kind::Fold,
        category: "Shaping & effects",
        description: "Fold waves back on themselves for new harmonics.",
        example: "FOLD\nDRIVE 5\nGAIN 0.4",
        parameters: "signed DRIVE · signed GAIN · 4× oversampled, 3.7 samples delay",
        aliases: "WAVEFOLDER",
    },
    Entry {
        code: "CRUSH",
        kind: Kind::Crush,
        category: "Shaping & effects",
        description: "Reduce amplitude resolution for digital texture.",
        example: "CRUSH\nBITS 5",
        parameters: "BITS 1–24 · signed GAIN",
        aliases: "BITCRUSH, BITCRUSHER",
    },
    Entry {
        code: "RING",
        kind: Kind::Ring,
        category: "Shaping & effects",
        description: "Multiply audio by an internal sine for metallic tones.",
        example: "RING\n40 Hz",
        parameters: "±20,000 Hz · signed GAIN",
        aliases: "RINGMOD, RING MOD",
    },
    Entry {
        code: "LFO",
        kind: Kind::Lfo,
        category: "Control & movement",
        description: "An oscillator with a slow default. Also works at audio frequencies.",
        example: "LFO\n0.3 Hz\nSINE",
        parameters: "±20,000 Hz (including sub-audio) · SINE / SAW / SQUARE · signed AMP",
        aliases: "—",
    },
    Entry {
        code: "ADSR",
        kind: Kind::Adsr,
        category: "Control & movement",
        description: "Shape a note’s lifetime. Patch any signal to Gate, or hold G.",
        example: "ADSR\nA 20 ms\nD 200 ms\nS 0.7\nR 400 ms",
        parameters: "A / D / R 1–10,000 ms · S 0–1 · Gate ≥ 0.5 · signed GAIN",
        aliases: "—",
    },
    Entry {
        code: "CLOCK",
        kind: Kind::Clock,
        category: "Control & movement",
        description: "Patchable Gate, Trigger and Phase outputs for a shared clock.",
        example: "CLOCK\n2 Hz",
        parameters: "RATE / Hz / BPM · Width 0–1 · Reset · signed AMP",
        aliases: "CLK",
    },
    Entry {
        code: "HOLD",
        kind: Kind::Hold,
        category: "Control & movement",
        description: "Sample the incoming signal at a regular rate.",
        example: "HOLD\nRATE 4 Hz",
        parameters: "RATE ±20,000 Hz · Gate rising edge overrides rate · signed AMP",
        aliases: "S&H, SAMPLE HOLD, SAMPLE & HOLD",
    },
    Entry {
        code: "SLEW",
        kind: Kind::Slew,
        category: "Control & movement",
        description: "Round off jumps. Turn stepped motion into a glide.",
        example: "SLEW\nTIME 150 ms",
        parameters: "TIME 1–2000 ms · one-pole smoothing time constant",
        aliases: "GLIDE, LAG",
    },
    Entry {
        code: "DC",
        kind: Kind::Dc,
        category: "Control & movement",
        description: "A constant control value, useful for offsetting a parameter.",
        example: "DC\nVALUE 0.5",
        parameters: "signed VALUE · DC is removed at the audio output",
        aliases: "CONST, CONSTANT",
    },
    Entry {
        code: "VCA",
        kind: Kind::Vca,
        category: "Utilities & output",
        description: "Control the loudness of incoming audio.",
        example: "VCA\nGAIN 0.8",
        parameters: "signed GAIN · modulation controls gain",
        aliases: "AMP, AMPLIFIER",
    },
    Entry {
        code: "GAIN",
        kind: Kind::Gain,
        category: "Utilities & output",
        description: "Scale audio or a control signal with signed gain.",
        example: "GAIN\nGAIN 0.5",
        parameters: "signed GAIN",
        aliases: "ATTENUATE",
    },
    Entry {
        code: "INVERT",
        kind: Kind::Invert,
        category: "Utilities & output",
        description: "Flip signal polarity. Try inverting an LFO.",
        example: "INVERT",
        parameters: "signed GAIN",
        aliases: "NEGATE",
    },
    Entry {
        code: "RECTIFY",
        kind: Kind::Rectify,
        category: "Utilities & output",
        description: "Turn both halves of a signal positive.",
        example: "RECTIFY",
        parameters: "signed GAIN",
        aliases: "RECTIFIER, ABS",
    },
    Entry {
        code: "MIX",
        kind: Kind::Mix,
        category: "Utilities & output",
        description: "Mix four channels with individual signed levels and a master gain. Body arrows sum into A; patch B, C and D at their blue input boxes.",
        example: "MIX\nGAIN 0.5\nLEVELA 1\nLEVELB 1\nLEVELC 1\nLEVELD 1",
        parameters: "A = body; BINPUT / CINPUT / DINPUT default to zero; LEVELA–LEVELD and master GAIN are signed. Existing body-only mixes are unchanged.",
        aliases: "MIXER, MIX4",
    },
    Entry {
        code: "OUT",
        kind: Kind::Out,
        category: "Utilities & output",
        description: "Send the sketch to your speakers.",
        example: "OUT\nGAIN 0.8",
        parameters: "signed GAIN · output is limited and DC-blocked",
        aliases: "OUTPUT",
    },
];

pub const RECIPES: &[(&str, &str)] = &[
    ("LPG plucks", "OSC (SAW) → LPG → OUT\nCLOCK → GATELENGTH (TIME 5 ms) → LPG.Gate\nLPG: GATE 0, RELEASE 180 ms. Increase Release for longer ringing."),
    ("Four-channel mixer", "OSC → MIX body (A)\nSecond OSC → MIX.B input\nNOISE → MIX.C input; COMB → MIX.D input\nSet each cable amount to 1; adjust A/B/C/D level and master Gain. MIX → OUT."),
    ("Phase motion", "OSC → MIX body (A)\nOSC → APF → MIX.B input\nMIX → OUT; LFO → APF.Cutoff\nUse cable amount 1 for both audio paths. Sweep APF cutoff to hear cancellation."),
    ("Sound controls sound", "NOISE → FOLLOWER → LPG.Gate\nOSC → LPG → OUT\nFOLLOWER Gain controls how far the gate opens."),
    ("Random movement", "RANDOM → OFFSET → XFADE.Mix (Replace base, amount 1)\nOFFSET: GAIN 0.5, VALUE 0.5 converts −1…1 to 0…1.\nPatch two sound sources to XFADE body and B input, then XFADE → OUT."),
    ("A painted melody", "CLOCK.Gate → STEPS.Clock\nSTEPS.Value → OSC.Frequency (Replace base, amount 1)\nSTEPS.Gate → ADSR.Gate\nOSC → VCA → OUT; ADSR → VCA.Gain (base 0)"),
    ("Time as a signal", "CLOCK.Phase → CURVE.Position\nCURVE.Value → LPF.Cutoff\nUse an audio oscillator for Position to turn the drawing into a waveform."),
    ("A rhythm from sound", "OSC → COMPARE → DIVIDER → GATELENGTH → ADSR.Gate"),
    ("A first voice", "OSC → LPF → OUT\nLFO → LPF.Cutoff"),
    (
        "A note with an envelope",
        "OSC → VCA → OUT\nCLOCK → ADSR.Gate → (envelope output) → VCA.Gain (base 0)",
    ),
    (
        "Stepped random filter",
        "OSC → LPF → OUT\nNOISE → HOLD → SLEW → LPF.Cutoff",
    ),
    (
        "A pulsing texture",
        "NOISE → BPF → VCA → DELAY → OUT\nCLOCK → VCA.Gain (base 0)",
    ),
    ("Folded metal", "OSC → FOLD → RING → OUT\nLFO → FOLD.Drive"),
    (
        "Opposite motion",
        "LFO → INVERT → LPF.Cutoff\nOSC → LPF → OUT",
    ),
];

pub fn markdown() -> String {
    let mut out = format!("# Squigs cheatsheet\n\nOpen **Modules** in the sidebar in the app for the searchable, click-to-place drawer. Open **Settings → Keyboard & module guide** (or press F1) for this reference beside your drawing.\n\nDraw a rectangle, put the module name on the first nonblank line, and connect it to another box with an arrow. Parameters go on separate lines. Click **Play** to listen.\n\n## {} working modules\n\n", MODULES.len());
    for category in CATEGORIES {
        out.push_str(&format!(
            "### {category}\n\n| Name | What it does | Parameters | Aliases |\n|---|---|---|---|\n"
        ));
        for e in MODULES.iter().filter(|e| e.category == *category) {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                e.code, e.description, e.parameters, e.aliases
            ));
        }
        out.push('\n');
    }
    out.push_str("## Copyable labels\n\n");
    for e in MODULES {
        out.push_str(&format!(
            "### {}\n\n```text\n{}\n```\n\n",
            e.code, e.example
        ));
    }
    out.push_str("## Small patches to try\n\n");
    for (name, sketch) in RECIPES {
        out.push_str(&format!("### {name}\n\n```text\n{sketch}\n```\n\n"));
    }
    out.push_str("## Sequencing and canvas editing\n\nDrag a blue parameter box horizontally to scrub its value; hold Shift for fine control. Double-click to type a number or a unit such as 120 ms. Enter commits; Escape cancels. No inspector is required. Click or drag STEPS boxes to fill or clear rhythm steps. Use NOTE SEQUENCER or MODE NOTES for note/value bars; Alt-click a note step for a rest, double-click it for a value. Draw freely inside CURVE (256 points) and patch its output to any blue parameter input. Edit module text directly on the canvas with double-click or Enter; Shift+Enter adds a line. Right-click for optional module settings, including probability, ratchets, glide and mode.\n\nSTEPS uses its internal frequency (steps/second) until Clock or Position is patched. External Clock waits for the first rising edge and plays step 1 on that edge. Position overrides Clock and scans 0–1 across the sequence. Reset wins over Clock in the same sample. Direction reverses clock-driven traversal. Notes mode outputs Hz; a new pitch cable to Frequency defaults explicitly to Replace base with amount 1. Clock Phase is a 0–1 ramp; Trigger and End outputs are one-sample pulses. Stop resets the patch; Play always starts from the beginning. Restart clears all runtime history, including effects and media feedback. External multiplier timing is learned after two edges and cannot predict sudden tempo changes.\n\nInspect any cable to see its source output trace and current value, or place SCOPE on the canvas. Multiple outputs are independently patchable. Signal arithmetic and switching work at audio rate. Scope capture is decimated for display and may alias; Fast captures every sample.\n\n## Routing\n\nEvery output is a universal signal. White solid cables enter a module body; green dashed cables enter named blue parameter boxes. A source may simultaneously feed the speakers, parameter inputs and feedback loops. LFO and OSC have the same frequency range.\n\nDrag from a white output dot, or use A to draw a cable. Drop onto a blue box to modulate that exact parameter. Drag the box to scrub its base value, or double-click to type. Select a cable and drag either end to repatch it. Double-click a cable to set its destination, signed amount, offset, and timing. Multiple cables to the same input are summed, including duplicates.\n\nLinear parameter value = base + sum(source × amount + offset). Replace base omits the base value for that destination while still summing all cable contributions. Frequency and cutoff also support octave cables: (base + summed Hz contributions) × 2^(summed octave contributions). Base edits are smoothed; external modulation is processed every sample. No source-dependent polarity conversion is applied. VCA Gain base 0 with an envelope amount 1 gives direct envelope control.\n\nADSR Gate opens at 0.5. HOLD Gate samples on a rising crossing of 0.5, overriding its internal rate when connected. G / latch controls ADSR only when Gate has no cable. Any signal can enter Gate; any signal can enter OUT. Constant DC and very slow signals may be inaudible at the speaker output.\n\nSelf-feedback, cross-coupled loops and nested networks are supported. z⁻¹ labels a one-sample causal boundary. Select 1 sample on another cable to move the boundary; Prefer live avoids an automatic delay where possible. An all-live cycle still needs a delay and is reported. Amount and offset apply to every cable. Feedback is not saturated or attenuated implicitly. Use GAIN, CLIP or DRIVE explicitly in a loop; final speaker protection is separate from internal OUT values. DELAY provides one sample to 2 seconds of memory. Nonfinite numerical results are reset to zero. This is not a zero-delay algebraic loop solver.\n\n## Sketch appearance\n\nEvery recognized module exposes its supported parameter boxes, when exposed. Click the blue + above a module to reveal ghost controls and show/hide them. Visible controls pack tightly above their module. These ports have stable identities independent of text ordering or label aliases. Compact labels show just the module name; the original multiline text remains editable. Notes support adjustable sizes. Select an arrow and drag its middle handle to bend it. Open **Library → Examples → Sound sketches · planning board** for audio-rate modulation, independent cutoff/resonance modulation, clocked envelopes and feedback examples.\n\n## Keyboard\n\n| Action | Shortcut |\n|---|---|\n| Select / pan | V / H (1 / 2) |\n| Box / arrow / text | R / A / T (3 / 4 / 5) |\n| Freehand / line | P / L (6 / 7) |\n| Play / stop | Space on canvas; normal spaces while typing |\n| Pan | H, middle drag, or scroll |\n| Zoom / fit | Command/Ctrl-scroll or pinch / Shift+1 |\n| Multiple selection | Shift-click or drag empty canvas |\n| Copy / paste / cut | Command/Ctrl C / V / X |\n| Duplicate | Command/Ctrl D |\n| Undo / redo | Command/Ctrl Z / Shift+Command/Ctrl Z |\n| Save / open | Command/Ctrl S / O |\n| Save as / new | Shift+Command/Ctrl S / Command/Ctrl N |\n| Edit selected label | Enter or double-click |\n| Finish editing | Enter (Shift+Enter for a new line) or Escape |\n| Delete | Delete / Backspace |\n| Envelope gate | Hold G with canvas focused |\n| Cheatsheet | F1 |\n\nText parameters accept Hz, kHz, ms, seconds, and percentages. Unrecognized labels remain drawings. This file is generated by `cargo run --example export_reference`.\n");
    out
}

/// The box a module needs for what is drawn in it.
pub fn module_size(kind: Kind) -> [f32; 2] {
    match kind {
        Kind::Modal => [440.0, 250.0],
        Kind::Sampler | Kind::Granular => [300.0, 190.0],
        Kind::Keyboard => [490.0, 210.0],
        Kind::PianoRoll => [650.0, 500.0],
        Kind::Dc => [160.0, 180.0],
        Kind::Pan => [290.0, 130.0],
        Kind::Adsr => [340.0, 170.0],
        Kind::Mix => [280.0, 190.0],
        Kind::Tts => [250.0, 120.0],
        Kind::Picture => [330.0, 300.0],
        Kind::TextFx => [350.0, 230.0],
        Kind::TextFile => [280.0, 180.0],
        Kind::Steps => [360.0, 170.0],
        Kind::Curve => [300.0, 150.0],
        Kind::Scope => [280.0, 140.0],
        Kind::Clock | Kind::Divider | Kind::Multiplier | Kind::Swing => [150.0, 96.0],
        _ => [144.0, 64.0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_catalog_example_and_alias_is_recognized() {
        let mut codes = std::collections::HashSet::new();
        for e in MODULES {
            assert!(codes.insert(e.code));
            assert_eq!(crate::parser::parse(e.example).unwrap().kind, e.kind);
            for alias in e.aliases.split(", ").filter(|s| *s != "—") {
                assert_eq!(crate::parser::parse(alias).unwrap().kind, e.kind, "{alias}");
            }
        }
        assert_eq!(codes.len(), MODULES.len());
        assert!(MODULES
            .iter()
            .any(|e| e.matches("random") && e.code == "NOISE"));
        assert!(MODULES
            .iter()
            .any(|e| e.matches("band pass") && e.code == "BPF"));
    }
}
