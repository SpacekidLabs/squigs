# Squigs cheatsheet

Open **Modules** in the sidebar in the app for the searchable, click-to-place drawer. Open **Settings → Keyboard & module guide** (or press F1) for this reference beside your drawing.

Draw a rectangle, put the module name on the first nonblank line, and connect it to another box with an arrow. Parameters go on separate lines. Click **Play** to listen.

## 84 working modules

### Sequencing & timing

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| KEYBOARD | Playable two-octave monophonic keyboard. Hold mouse keys or select and play A W S E D F T G Y H U J K O L P ;. Last pressed key wins. | Pitch Hz, Gate, Trigger, Velocity and Raw MIDI outputs. Root sets the displayed octave; Note/Gate allow signal control. Press Play; typing in text fields never plays notes. | KEYS, KBD |
| PIANO ROLL | Eight-voice piano roll with editable lengths, velocities and rests. Each voice has independent pitch, gate, trigger and velocity outputs. | Click to add; drag to move; drag right edge to resize; Shift-drag changes velocity; Option/Alt-click erases. Clock advances one column, Reset restarts, Position scans the grid. Rate is columns/second; Root scrolls pitch view. Transpose buttons shift by ±1 or ±12 semitones; Semitones accepts modulation (±48). V1–V8 each expose Hz / Gate / Trig / Vel. Sustained notes keep their voice; notes beyond eight wait for a free voice. Legacy Pitch Hz / Gate / Trigger / Velocity / Raw MIDI outputs keep latest-note priority; Phase / End are shared. | PIANOROLL, ROLL |
| TRANSPOSE | Transpose an incoming pitch in Hz by a semitone interval; +12 is one octave up. | Semitones −48…48; fractional values allow fine tuning. This transforms control pitch, not recorded audio. | TRANSPOSER |
| STEPS | Fill step boxes to create a rhythm; Gate, Trigger, Phase and End outputs. | Clock, Reset, Position, Direction, Length 1–32, Width; per-step probability, ratchets and glide | SEQ, SEQUENCER, STEP SEQUENCER, NOTE SEQUENCER |
| CURVE | Draw a looping function or scrub its Position with any signal. | Frequency, Reset, Position, Gain; 2–256 drawable points | FUNCTION |
| DIVIDER | One pulse every N incoming clock edges, starting on the first edge. | Ratio 1–64, Reset, gate Width; internal rate when body is unpatched | DIV |
| MULTIPLIER | Fill each measured clock interval with evenly spaced pulses. | Ratio 1–64; learns external period after two rising edges; internal rate otherwise | MULT |
| SWING | Delay every other clock edge by part of its interval. | Swing 0–0.95 of an interval; Reset and gate Width | — |
| GATELENGTH | Turn a rising edge into a gate of a chosen duration. | Time 1 sample–2 s, Reset; retriggers restart the gate | GATE LENGTH |

### Math & inspection

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| MIN | Output the smaller of body input A and B input each sample. | B input accepts a constant or a cable; useful for upper bounds and intersecting control curves. | MINIMUM |
| MAX | Output the larger of body input A and B input each sample. | B input accepts a constant or a cable; useful for lower bounds and combining envelopes. | MAXIMUM |
| QUANTIZER | Snap pitch to chromatic, major, minor or pentatonic notes. | Hz → Hz; Notes means MIDI → Hz; Raw means MIDI → MIDI; Root in semitones | QUANT |
| MULTIPLY | Multiply the body input by the B parameter signal. | A at body × B input; use Replace base on the B cable for pure multiplication | MUL |
| COMPARE | Output 1 when the body input is at or above Threshold; otherwise 0. | Signed Threshold; audio-rate comparison | CMP |
| SWITCH | Choose the body input A or parameter input B. | Select below 0.5 → A; at or above 0.5 → B | — |
| SCOPE | See a signal directly on the canvas; output passes it through unchanged. | Autoscaled trace; inspector offers Fast / Audio / Motion / Slow capture | — |

### Sources

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| PICTURE | A live picture: shift, rotate, recolor and feed the result back. Drop an image or connect whole picture/text media. Brightness/RGB scan outputs drive any signal input. | Frame rate 0.25–30 updates/s; Shift X/Y wrap; Rotation degrees; Brightness ±1; Contrast 0–4; Feedback 0–1 blends the previous result before transforming. Position/Y scan; Speed; Freeze; Reset; Gain. Up to 64×64 pixels. Text input becomes a colored character-bit pattern. Whole-media cables ignore scalar amount/offset. | IMAGE FX, LIVE IMAGE, VISUAL FEEDBACK |
| TEXT FX | Live text: shift characters, scroll, scramble and feed the result back. Pictures become brightness-mapped characters; normalized and raw character outputs drive sound. | Frame rate 0.25–30 updates/s; Character shift ±95; Scroll ±256; Scramble 0–1; Feedback 0–1 chooses previous-result characters. Position/Speed scan; Freeze; Reset; Gain. Up to 256 Unicode characters. Whole-media input replaces local words. Main is code/127 clamped 0–1; Raw is Unicode. Full live text-to-speech is not supported; use numeric vowel modulation. | TEXTFX, LIVE TEXT, WORDS, SCRAMBLE |
| SYNTH | A whole voice: oscillator, filter and envelope. Drop KEYBOARD Pitch and Gate on it. | SINE, SAW or SQUARE; Width of the square. Pitch cables land on Frequency, gates on Gate. Cutoff and Q of a 24 dB ladder filter; Depth 0–1 is how far the envelope opens it (6 octaves). Attack, Decay, Sustain, Release; Velocity; Gain. | SYNTH VOICE |
| WAVETABLE | Morph through waves: freehand lines cabled into it, or an audio file dropped on it. | Position 0–1 moves through the waves, at audio rate if you like; Frequency; Gain. Lines count from left to right; a file is read in frames of 2048 samples, a short one as a single cycle; up to 64 waves, files before lines. Without any: sine, triangle, saw, square. | WAVE TABLE |
| STRUCK | A bar hit by a hammer. RESONATOR BANK is the same idea without the hammer. | Trigger strikes, at Velocity. Frequency, Decay; Position from the end (0) to the middle (1); Brightness: hardness of the hammer; Material from wood (0) to metal (1); Gain. Sound into the body rings it too. | STRUCK BAR |
| PLUCKED | A plucked string. | Trigger plucks, at Velocity. Frequency, Decay; Position of the finger; Brightness; Gain. Sound into the body shakes the string. | PLUCK |
| BOWED | A bowed string: it sounds as long as Gate is up. | Gate moves the bow, Velocity how fast; Depth is its pressure; Position from the bridge; Frequency, Brightness; Attack, Release; Gain. Sound into the body moves the bow. | BOW |
| BLOWN | A pipe with a reed: it sounds as long as Gate is up. | Gate blows, Velocity how hard; Breathiness; Frequency; Brightness: how hard the reed is pressed; Attack, Release; Gain. Sound into the body is breath too. | BLOW |
| KICK | A bass drum. Send it a trigger or gate and it sounds. | Body or Trigger: a rising edge through 0.5 strikes; Velocity 0–1 is read then. Frequency is where the pitch ends, Depth 0–1 how far it falls; Decay to −60 dB; Drive; Gain. | BASS DRUM |
| SNARE | A snare drum: two tones and a burst of wires. | Body or Trigger strikes; Velocity. Frequency and Decay; Mix from tone (0) to wires (1); Brightness 0–1 of the wires; Gain. | SNARE DRUM |
| HAT | A hi-hat. A short Decay is closed, a long one open. | Body or Trigger strikes; Velocity. Frequency of the metal, Decay, Brightness 0–1; Gain. | HIHAT, HI-HAT |
| COLOR NOISE | Noise from dark to bright: brown, pink, white. | Brightness −1 brown · 0 pink · 1 white, and everything between; Frequency new values per second; Gain. | COLOUR NOISE, PINK NOISE |
| DUST | Single impulses at random moments. Its Trigger output strikes things. | Density: impulses per second, 0–5000. Out gives impulses of random height, Trigger 1 ms pulses. | — |
| CRACKLE | A chaotic map that hisses, then crackles. | Frequency: steps per second; Depth 0–1 from calm to violent; Gain. | — |
| GENDY | A wave whose corners wander: stochastic synthesis after Xenakis. | Frequency; Depth 0–1 how far heights step each time round; Spread 0–1 how far distances step (pitch wanders); Gain. | STOCHASTIC |
| SAMPLER | Drop audio onto this module. Trigger a one-shot or loop a sample region with pitch and reverse playback. | Trigger / Reset restart; Position sets sample start; End sets region end; Speed signed; Semitones ±48; Loop; Gain. End pulses at region boundaries. With Trigger patched, waits for an edge. | SAMPLE |
| GRANULAR | Drop audio onto this module. Overlap windowed grains for clouds, frozen textures and independent pitch and scan speed. | Position; Speed scans independently of Semitones; Grain size 5–500 ms; Density 1–100 grains/s; Spread 0–1; Gate stops new grains; Trigger / Reset restart; Loop; Gain. Up to 32 grains, mono. | GRAINS |
| TEXT | Readable text with a Unicode output; connect its body output to TTS for speech. | Position 0–1, Speed, Loop, Reset, Gain. Text is all non-parameter lines after TEXT. | TEXT FILE |
| TTS | Local Fred speech from text, or an audio-rate vowel/formant synthesizer from signals. | Trigger (rising edge restarts one-shot speech), Frequency (120 = original speech pitch), Speed, Vowel index, Formant shift, Voicing, Breathiness, Loop, Reset, Gain. Formant controls apply in numeric vowel mode. | TEXT TO SPEECH, SPEECH, VOICE SYNTH, SPEECH SYNTHESIZER |
| RANDOM | Stepped random bipolar voltage from an internal clock; each module has its own sequence. | Absolute Rate 0–20,000 Hz; zero holds the last value. Output −1…1 × Gain; starts with a fresh value. | RAND |
| OSC | The voice: sine, saw, or square waves. | ±20,000 Hz · SINE / SAW / SQUARE · signed AMP | OSCILLATOR, VCO, SINE, SAW, SQUARE |
| NOISE | White noise for hiss, percussion, and random motion. | signed AMP | — |

### Filters

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| MODAL | Draw eight resonances to turn noise, samples or speech into bells and imaginary materials. Drag peaks to tune and balance; Shift-drag for individual decay. | Frequency 20–4000 Hz; Material 0–1 stretches mode ratios toward metal; Brightness 0–1 opens upper modes; Decay 0.02–10 s (60 dB ring time), multiplied by each mode's 0.1–4 decay. Mix; Reset clears ringing on a rising edge; Gain. Eight mono modes; PARTIAL index ratio level decay. Requires an input. Modes above 45% of sample rate are muted. | RESONATOR BANK, KLANK |
| DCBLOCK | Remove constant offsets inside a patch or feedback loop. | Cutoff sets the one-pole DC removal rate (minimum 1 Hz). Low frequencies are attenuated too. | DC BLOCK, DC BLOCKER |
| LPG | A low-pass gate: opening brightens and amplifies the input, then rings down. | Gate 0–1; Cutoff at full opening; Attack / Release time constants; signed Gain. Patch a clock or envelope to Gate. | LOWPASSGATE, LOW PASS GATE |
| APF | Shift phase without changing steady-state magnitude; mix with dry audio for phase cancellation. | Cutoff 1–20,000 Hz sets the −90° point of a first-order all-pass. Modulate it for moving phase. | ALLPASS, ALLPASSFILTER, ALL PASS |
| COMB | A tuned feedback delay with damping for resonant strings and metallic echoes. | Time 1 sample–2 s (pitch roughly 1 / Time); signed Feedback; Cutoff damps repeats; Mix 0–1. Feedback is uncapped. | RESONATOR |
| LPF | Let the lows through; soften the bright edges. | 0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20 | LOWPASS, LOW PASS |
| HPF | Let the highs through; remove low rumble. | 0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20 | HIGHPASS, HIGH PASS |
| BPF | Keep a band around the center frequency. | 0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20 | BANDPASS, BAND PASS |
| NOTCH | Cut a band out of the signal. | 0–20,000 Hz · Q 0.1–100 · MODEL CLEAN, LADDER or GRIT; the last two self-oscillate from Q 20 | BANDSTOP, BAND STOP |

### Shaping & effects

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| PHASER | Four swept all-pass stages create moving notches when mixed with dry audio. | Rate Hz; Depth 0–1 sweeps up to ±3 octaves around Cutoff. Signed Feedback bounded to ±0.95; Mix and Gain. Mono. | PHASE SHIFTER |
| FLANGER | A short modulated delay creates sweeping comb-filter coloration. | Rate Hz; Time 0.1–20 ms center delay; Depth 0–1; signed Feedback bounded to ±0.95; Mix and Gain. Mono. | FLANGE |
| CHORUS | Three offset modulated delay voices thicken a mono signal. | Rate Hz; Time 5–50 ms center delay; Depth 0–1; signed Feedback bounded to ±0.95; Mix and Gain. Mono; use PAN for placement. | — |
| REVERB | Damped parallel combs and all-pass diffusion create a reverberant tail. | Release 0.05–10 s is nominal low-frequency 60 dB decay time. Cutoff damps high frequencies; Mix and Gain. Mono algorithmic reverb. | REVERBERATOR |
| TREMOLO | Sine-wave amplitude modulation for pulsing textures. | Rate in Hz (signed); Mix is depth, 0 dry and 1 full modulation; signed Gain. | TREM |
| NOISEGATE | Attenuate quiet signals with a peak detector and smooth opening and closing. | Threshold is linear amplitude. Attack opens the gate; Release controls detector decay and closing. No lookahead. | NOISE GATE |
| WRAP | Wrap an overdriven signal into a repeating bipolar range for sharp digital harmonics. | Output = wrap(input × Drive, −1…1) × Gain; upper endpoint wraps to −1. 4× oversampled; delays by 3.7 samples. | WAVEWRAP, WAVE WRAPPER |
| COMPRESSOR | Peak-envelope compressor with attack, release, ratio and makeup gain. | Threshold is linear amplitude (0.25 ≈ −12 dBFS), Ratio 1…64, Attack/Release seconds, Gain is makeup gain. Level output is the applied gain reduction factor (1 = unchanged). No lookahead; transients can pass. | COMP |
| REDUCE | Hold audio samples at a lower rate for crunchy digital aliasing. | Absolute Rate 0–20,000 Hz; zero freezes the last sample. Signed Gain. Pair with CRUSH for bit and rate reduction. | DOWNSAMPLE, DECIMATE |
| DELAY | Echoes with a little memory. | TIME one sample–2 s · signed FEEDBACK · MIX 0–1 | — |
| DRIVE | Soft saturation for warmth and grit. | signed DRIVE · signed GAIN · 4× oversampled, 3.7 samples delay | OVERDRIVE, SATURATE |
| CLIP | Chop peaks at an adjustable threshold. | THRESHOLD 0.0001–100 · signed GAIN · 4× oversampled, 3.7 samples delay | CLIPPER |
| FOLD | Fold waves back on themselves for new harmonics. | signed DRIVE · signed GAIN · 4× oversampled, 3.7 samples delay | WAVEFOLDER |
| CRUSH | Reduce amplitude resolution for digital texture. | BITS 1–24 · signed GAIN | BITCRUSH, BITCRUSHER |
| RING | Multiply audio by an internal sine for metallic tones. | ±20,000 Hz · signed GAIN | RINGMOD, RING MOD |

### Control & movement

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| KNOB | Rotary control. Patch Out to any parameter; set cable amount and offset for its range. | Value 0–1. Connect to a blue parameter input. | SLIDER |
| FADER | Vertical fader. Patch Out to any parameter; set cable amount and offset for its range. | Value 0–1. Connect to a blue parameter input. | SLIDER |
| TOGGLE | On/off toggle. Patch Out to any parameter; set cable amount and offset for its range. | Value 0–1. Connect to a blue parameter input. | SLIDER |
| FOLLOWER | Extract a smooth envelope from audio to move another parameter. | Rectified input; separate Attack / Release time constants; signed Gain. No gate is needed. | ENVFOLLOW, ENVELOPE FOLLOWER |
| LFO | An oscillator with a slow default. Also works at audio frequencies. | ±20,000 Hz (including sub-audio) · SINE / SAW / SQUARE · signed AMP | — |
| ADSR | Shape a note’s lifetime. Patch any signal to Gate, or hold G. | A / D / R 1–10,000 ms · S 0–1 · Gate ≥ 0.5 · signed GAIN | — |
| CLOCK | Patchable Gate, Trigger and Phase outputs for a shared clock. | RATE / Hz / BPM · Width 0–1 · Reset · signed AMP | CLK |
| HOLD | Sample the incoming signal at a regular rate. | RATE ±20,000 Hz · Gate rising edge overrides rate · signed AMP | S&H, SAMPLE HOLD, SAMPLE & HOLD |
| SLEW | Round off jumps. Turn stepped motion into a glide. | TIME 1–2000 ms · one-pole smoothing time constant | GLIDE, LAG |
| DC | A constant control value, useful for offsetting a parameter. | signed VALUE · DC is removed at the audio output | CONST, CONSTANT |

### Utilities & output

| Name | What it does | Parameters | Aliases |
|---|---|---|---|
| PAN | Constant-power stereo panning: −1 left, 0 center, +1 right. Drag the canvas slider. | Pan and Gain accept modulation. Stereo output to OUT preserves both channels. Left/Right outputs can be processed separately, then patched to OUT Left input / Right input. Other module bodies consume a mono downmix. | PANNER |
| CONVERT | An explicit, reusable scalar conversion. | Select 0 direct, 1 bipolar, 2 MIDI note to Hz, 3 gate threshold, 4 normalized vowel index. Gain scales output. | CONVERTER |
| XFADE | Continuously blend body input A with the B parameter signal. | Mix 0 → A, 1 → B, 0.5 → equal linear blend; signed master Gain. B input base defaults to zero. | CROSSFADE, CROSSFADER |
| OFFSET | Scale and shift any signal, including turning bipolar motion into unipolar control. | Output = body input × signed Gain + Value. Default OFFSET alone is unity gain with zero offset. | SCALE, BIAS |
| VCA | Control the loudness of incoming audio. | signed GAIN · modulation controls gain | AMP, AMPLIFIER |
| GAIN | Scale audio or a control signal with signed gain. | signed GAIN | ATTENUATE |
| INVERT | Flip signal polarity. Try inverting an LFO. | signed GAIN | NEGATE |
| RECTIFY | Turn both halves of a signal positive. | signed GAIN | RECTIFIER, ABS |
| MIX | Mix four channels with individual signed levels and a master gain. Body arrows sum into A; patch B, C and D at their blue input boxes. | A = body; BINPUT / CINPUT / DINPUT default to zero; LEVELA–LEVELD and master GAIN are signed. Existing body-only mixes are unchanged. | MIXER, MIX4 |
| OUT | Send the sketch to your speakers. | signed GAIN · output is limited and DC-blocked | OUTPUT |

## Copyable labels

### MODAL

```text
MODAL
FREQ 240
MATERIAL 0.65
BRIGHTNESS 0.85
DECAY 1.5 s
MIX 1
GAIN 4
```

### PICTURE

```text
PICTURE
FRAMERATE 12
FEEDBACK 0.35
ROTATE 2
```

### TEXT FX

```text
TEXT FX
hello strange world
FRAMERATE 4
CHARSHIFT 1
FEEDBACK 0.5
```

### SYNTH

```text
SYNTH
SAW
CUTOFF 400
Q 2
DEPTH 0.5
ATTACK 5 ms
DECAY 200 ms
SUSTAIN 0.7
RELEASE 300 ms
```

### WAVETABLE

```text
WAVETABLE
220 Hz
POSITION 0
```

### STRUCK

```text
STRUCK
220 Hz
DECAY 1 s
BRIGHTNESS 0.5
```

### PLUCKED

```text
PLUCKED
220 Hz
DECAY 2 s
BRIGHTNESS 0.5
```

### BOWED

```text
BOWED
220 Hz
DEPTH 0.6
ATTACK 60 ms
RELEASE 200 ms
```

### BLOWN

```text
BLOWN
220 Hz
BREATHINESS 0.2
ATTACK 40 ms
RELEASE 150 ms
```

### KICK

```text
KICK
FREQ 50
DECAY 500 ms
DEPTH 0.6
DRIVE 1.5
```

### SNARE

```text
SNARE
FREQ 180
DECAY 250 ms
MIX 0.6
BRIGHTNESS 0.5
```

### HAT

```text
HAT
FREQ 400
DECAY 120 ms
BRIGHTNESS 0.5
```

### COLOR NOISE

```text
COLOR NOISE
BRIGHTNESS 0
```

### DUST

```text
DUST
DENSITY 20
```

### CRACKLE

```text
CRACKLE
8000 Hz
DEPTH 0.6
```

### LOGISTIC

```text
LOGISTIC
8 Hz
DEPTH 0.9
```

### LORENZ

```text
LORENZ
1 Hz
DEPTH 0.6
```

### GENDY

```text
GENDY
110 Hz
DEPTH 0.1
SPREAD 0.2
```

### SAMPLER

```text
SAMPLER
LOOP 0
SPEED 1
GAIN 0.7
```

### GRANULAR

```text
GRANULAR
GRAINSIZE 80 ms
DENSITY 20
SPREAD 0.1
SPEED 0.25
GAIN 0.7
```

### KNOB

```text
KNOB
VALUE 0.5
```

### FADER

```text
FADER
VALUE 0.5
```

### TOGGLE

```text
TOGGLE
VALUE 0.5
```

### PHASER

```text
PHASER
RATE 0.2
DEPTH 0.6
CUTOFF 800
FEEDBACK 0.3
MIX 0.5
```

### FLANGER

```text
FLANGER
RATE 0.2
TIME 3 ms
DEPTH 0.6
FEEDBACK 0.3
MIX 0.5
```

### CHORUS

```text
CHORUS
RATE 0.8
TIME 20 ms
DEPTH 0.6
FEEDBACK 0
MIX 0.5
```

### REVERB

```text
REVERB
RELEASE 2 s
CUTOFF 6000
MIX 0.35
```

### TREMOLO

```text
TREMOLO
RATE 4
MIX 0.75
```

### NOISEGATE

```text
NOISEGATE
THRESHOLD 0.02
ATTACK 2 ms
RELEASE 100 ms
```

### DCBLOCK

```text
DCBLOCK
CUTOFF 10 Hz
```

### MIN

```text
MIN
BINPUT 0.5
```

### MAX

```text
MAX
BINPUT 0
```

### WRAP

```text
WRAP
DRIVE 2
GAIN 0.5
```

### KEYBOARD

```text
KEYBOARD
ROOT 48
VELOCITY 0.8
```

### PIANO ROLL

```text
PIANO ROLL
RATE 4
LENGTH 16
ROOT 48
```

### PAN

```text
PAN
PAN 0
GAIN 1
```

### TRANSPOSE

```text
TRANSPOSE
SEMITONES 12
```

### COMPRESSOR

```text
COMPRESSOR
THRESHOLD 0.25
RATIO 4
ATTACK 10 ms
RELEASE 150 ms
```

### TEXT

```text
TEXT
Hello, this is Squigs.
```

### TTS

```text
TTS
```

### CONVERT

```text
CONVERT
SELECT 2
```

### LPG

```text
LPG
GATE 0
CUTOFF 12000 Hz
ATTACK 2 ms
RELEASE 180 ms
```

### APF

```text
APF
CUTOFF 1000 Hz
```

### COMB

```text
COMB
TIME 10 ms
FEEDBACK 0.7
CUTOFF 6000 Hz
MIX 1
```

### XFADE

```text
XFADE
BINPUT 0
MIX 0.5
GAIN 1
```

### FOLLOWER

```text
FOLLOWER
ATTACK 10 ms
RELEASE 150 ms
GAIN 1
```

### REDUCE

```text
REDUCE
RATE 4000 Hz
GAIN 1
```

### RANDOM

```text
RANDOM
RATE 2 Hz
GAIN 1
```

### OFFSET

```text
OFFSET
GAIN 0.5
VALUE 0.5
```

### STEPS

```text
STEPS
GATES 1 0 0 0 1 0 0 0
```

### CURVE

```text
CURVE
FREQ 0.25
POINTS 0 0.5 1 0.5 0 -0.5 -1 -0.5
```

### DIVIDER

```text
DIVIDER
RATIO 4
```

### MULTIPLIER

```text
MULTIPLIER
RATIO 2
```

### SWING

```text
SWING
SWING 0.25
```

### GATELENGTH

```text
GATELENGTH
TIME 80 ms
```

### QUANTIZER

```text
QUANTIZER
MODE HZ
SCALE MINOR
ROOT 0
```

### MULTIPLY

```text
MULTIPLY
BINPUT 1
```

### COMPARE

```text
COMPARE
THRESHOLD 0
```

### SWITCH

```text
SWITCH
BINPUT 0
SELECT 0
```

### SCOPE

```text
SCOPE
```

### OSC

```text
OSC
220 Hz
SAW
```

### NOISE

```text
NOISE
AMP 0.3
```

### LPF

```text
LPF
800 Hz
Q 0.7
```

### HPF

```text
HPF
400 Hz
Q 0.7
```

### BPF

```text
BPF
1200 Hz
Q 2
```

### NOTCH

```text
NOTCH
1000 Hz
Q 2
```

### DELAY

```text
DELAY
TIME 300 ms
FEEDBACK 0.35
MIX 0.4
```

### DRIVE

```text
DRIVE
DRIVE 3
GAIN 0.5
```

### CLIP

```text
CLIP
THRESHOLD 0.2
```

### FOLD

```text
FOLD
DRIVE 5
GAIN 0.4
```

### CRUSH

```text
CRUSH
BITS 5
```

### RING

```text
RING
40 Hz
```

### LFO

```text
LFO
0.3 Hz
SINE
```

### ADSR

```text
ADSR
A 20 ms
D 200 ms
S 0.7
R 400 ms
```

### CLOCK

```text
CLOCK
2 Hz
```

### HOLD

```text
HOLD
RATE 4 Hz
```

### SLEW

```text
SLEW
TIME 150 ms
```

### DC

```text
DC
VALUE 0.5
```

### VCA

```text
VCA
GAIN 0.8
```

### GAIN

```text
GAIN
GAIN 0.5
```

### INVERT

```text
INVERT
```

### RECTIFY

```text
RECTIFY
```

### MIX

```text
MIX
GAIN 0.5
LEVELA 1
LEVELB 1
LEVELC 1
LEVELD 1
```

### OUT

```text
OUT
GAIN 0.8
```

## Small patches to try

### LPG plucks

```text
OSC (SAW) → LPG → OUT
CLOCK → GATELENGTH (TIME 5 ms) → LPG.Gate
LPG: GATE 0, RELEASE 180 ms. Increase Release for longer ringing.
```

### Four-channel mixer

```text
OSC → MIX body (A)
Second OSC → MIX.B input
NOISE → MIX.C input; COMB → MIX.D input
Set each cable amount to 1; adjust A/B/C/D level and master Gain. MIX → OUT.
```

### Phase motion

```text
OSC → MIX body (A)
OSC → APF → MIX.B input
MIX → OUT; LFO → APF.Cutoff
Use cable amount 1 for both audio paths. Sweep APF cutoff to hear cancellation.
```

### Sound controls sound

```text
NOISE → FOLLOWER → LPG.Gate
OSC → LPG → OUT
FOLLOWER Gain controls how far the gate opens.
```

### Random movement

```text
RANDOM → OFFSET → XFADE.Mix (Replace base, amount 1)
OFFSET: GAIN 0.5, VALUE 0.5 converts −1…1 to 0…1.
Patch two sound sources to XFADE body and B input, then XFADE → OUT.
```

### A painted melody

```text
CLOCK.Gate → STEPS.Clock
STEPS.Value → OSC.Frequency (Replace base, amount 1)
STEPS.Gate → ADSR.Gate
OSC → VCA → OUT; ADSR → VCA.Gain (base 0)
```

### Time as a signal

```text
CLOCK.Phase → CURVE.Position
CURVE.Value → LPF.Cutoff
Use an audio oscillator for Position to turn the drawing into a waveform.
```

### A rhythm from sound

```text
OSC → COMPARE → DIVIDER → GATELENGTH → ADSR.Gate
```

### A first voice

```text
OSC → LPF → OUT
LFO → LPF.Cutoff
```

### A note with an envelope

```text
OSC → VCA → OUT
CLOCK → ADSR.Gate → (envelope output) → VCA.Gain (base 0)
```

### Stepped random filter

```text
OSC → LPF → OUT
NOISE → HOLD → SLEW → LPF.Cutoff
```

### A pulsing texture

```text
NOISE → BPF → VCA → DELAY → OUT
CLOCK → VCA.Gain (base 0)
```

### Folded metal

```text
OSC → FOLD → RING → OUT
LFO → FOLD.Drive
```

### Opposite motion

```text
LFO → INVERT → LPF.Cutoff
OSC → LPF → OUT
```

## Sequencing and canvas editing

Drag a blue parameter box horizontally to scrub its value; hold Shift for fine control. Double-click to type a number or a unit such as 120 ms. Enter commits; Escape cancels. No inspector is required. Click or drag STEPS boxes to fill or clear rhythm steps. Use NOTE SEQUENCER or MODE NOTES for note/value bars; Alt-click a note step for a rest, double-click it for a value. Draw freely inside CURVE (256 points) and patch its output to any blue parameter input. Edit module text directly on the canvas with double-click or Enter; Shift+Enter adds a line. Right-click for optional module settings, including probability, ratchets, glide and mode.

STEPS uses its internal frequency (steps/second) until Clock or Position is patched. External Clock waits for the first rising edge and plays step 1 on that edge. Position overrides Clock and scans 0–1 across the sequence. Reset wins over Clock in the same sample. Direction reverses clock-driven traversal. Notes mode outputs Hz; a new pitch cable to Frequency defaults explicitly to Replace base with amount 1. Clock Phase is a 0–1 ramp; Trigger and End outputs are one-sample pulses. Stop resets the patch; Play always starts from the beginning. Restart clears all runtime history, including effects and media feedback. External multiplier timing is learned after two edges and cannot predict sudden tempo changes.

Inspect any cable to see its source output trace and current value, or place SCOPE on the canvas. Multiple outputs are independently patchable. Signal arithmetic and switching work at audio rate. Scope capture is decimated for display and may alias; Fast captures every sample.

## Routing

Every output is a universal signal. White solid cables enter a module body; green dashed cables enter named blue parameter boxes. A source may simultaneously feed the speakers, parameter inputs and feedback loops. LFO and OSC have the same frequency range.

Drag from a white output dot, or use A to draw a cable. Drop onto a blue box to modulate that exact parameter. Drag the box to scrub its base value, or double-click to type. Select a cable and drag either end to repatch it. Double-click a cable to set its destination, signed amount, offset, and timing. Multiple cables to the same input are summed, including duplicates.

Linear parameter value = base + sum(source × amount + offset). Replace base omits the base value for that destination while still summing all cable contributions. Frequency and cutoff also support octave cables: (base + summed Hz contributions) × 2^(summed octave contributions). Base edits are smoothed; external modulation is processed every sample. No source-dependent polarity conversion is applied. VCA Gain base 0 with an envelope amount 1 gives direct envelope control.

ADSR Gate opens at 0.5. HOLD Gate samples on a rising crossing of 0.5, overriding its internal rate when connected. G / latch controls ADSR only when Gate has no cable. Any signal can enter Gate; any signal can enter OUT. Constant DC and very slow signals may be inaudible at the speaker output.

Self-feedback, cross-coupled loops and nested networks are supported. z⁻¹ labels a one-sample causal boundary. Select 1 sample on another cable to move the boundary; Prefer live avoids an automatic delay where possible. An all-live cycle still needs a delay and is reported. Amount and offset apply to every cable. Feedback is not saturated or attenuated implicitly. Use GAIN, CLIP or DRIVE explicitly in a loop; final speaker protection is separate from internal OUT values. DELAY provides one sample to 2 seconds of memory. Nonfinite numerical results are reset to zero. This is not a zero-delay algebraic loop solver.

## Sketch appearance

Every recognized module exposes its supported parameter boxes, when exposed. Click the blue + above a module to reveal ghost controls and show/hide them. Visible controls pack tightly above their module. These ports have stable identities independent of text ordering or label aliases. Compact labels show just the module name; the original multiline text remains editable. Notes support adjustable sizes. Select an arrow and drag its middle handle to bend it. Open **Library → Examples → Sound sketches · planning board** for audio-rate modulation, independent cutoff/resonance modulation, clocked envelopes and feedback examples.

## Keyboard

| Action | Shortcut |
|---|---|
| Select / pan | V / H (1 / 2) |
| Box / arrow / text | R / A / T (3 / 4 / 5) |
| Freehand / line | P / L (6 / 7) |
| Play / stop | Space on canvas; normal spaces while typing |
| Pan | H, middle drag, or scroll |
| Zoom / fit | Command/Ctrl-scroll or pinch / Shift+1 |
| Multiple selection | Shift-click or drag empty canvas |
| Copy / paste / cut | Command/Ctrl C / V / X |
| Duplicate | Command/Ctrl D |
| Undo / redo | Command/Ctrl Z / Shift+Command/Ctrl Z |
| Save / open | Command/Ctrl S / O |
| Save as / new | Shift+Command/Ctrl S / Command/Ctrl N |
| Edit selected label | Enter or double-click |
| Finish editing | Enter (Shift+Enter for a new line) or Escape |
| Delete | Delete / Backspace |
| Envelope gate | Hold G with canvas focused |
| Cheatsheet | F1 |

Text parameters accept Hz, kHz, ms, seconds, and percentages. Unrecognized labels remain drawings. This file is generated by `cargo run --example export_reference`.
