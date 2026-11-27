# Base parameter controls

The ranges below apply to blue canvas controls and inspector edits. Module text
can express wider values where the audio engine supports them; modulation retains
its own audio-rate behavior. In particular, explicit audio-rate clock text,
through-zero frequency modulation, and feedback above unity remain possible.

| Parameters | Editing range |
| --- | --- |
| Frequency | 0–20,000 Hz for oscillators, LFOs, ring modulation, sample hold, random and rate reduction |
| Frequency: clock | 1–600 BPM |
| Frequency: steps, piano roll, curve, divider, multiplier, swing | 0–100 Hz |
| Frequency: phaser, flanger, chorus, tremolo | 0–20 Hz |
| Frequency: speech | 20–960 Hz |
| Cutoff | 0–20,000 Hz; DC blocker: 1–100 Hz |
| Resonance | 0.1–100 |
| Time | 0.000021–2 seconds; flanger: 0.1–20 ms; chorus: 5–50 ms |
| Attack, decay, release | 1 ms–10 seconds; reverb release: 50 ms–10 seconds |
| Depth, mix, sustain, width, position, Y, voicing, breathiness, velocity | 0–1 |
| Gate, clock input, reset, trigger | 0–1 |
| Loop | 0 or 1 |
| Pan, direction | −1–1 |
| Note | Integer MIDI note 0–127 |
| Root | Integer 0–127; keyboard and piano roll: 0–104 |
| Semitones | −48–48 |
| Length | Integer 1–32 |
| Ratio | 1–64; integer for clock utilities, fractional for compressors |
| Bits | Integer 1–24 |
| Swing | 0–0.95 |
| Select | 0–1; converter: integer 0–4 |
| Phoneme | 0–4, including fractional vowel interpolation |
| Formant | 0.25–4× |
| Speed | −16–16×; speech: −8–8× |
| Drive | 0–100 |
| Threshold | 0.0001–10; compressor: 0.001–1; noise gate: 0.0001–1; comparator: −1,000,000–1,000,000 |
| Feedback | −1–1; phaser, flanger, chorus: −0.95–0.95 |
| Gain, A/B/C/D levels | −16–16, including polarity inversion |
| Value, B/C/D input, left/right input | −1,000,000–1,000,000 signal constants |

Frequency, time, thresholds, gain and general signal constants use nonlinear
scrubbing for precision near zero and access to large values. Bipolar fills put
zero in the center. Every fill uses its control's actual bounds. Shift reduces
drag sensitivity by ten. Integer controls retain fractional drag accumulation
and round only when writing the value.

The catalog-wide regression test checks every exposed parameter's default,
bounds, extreme drags, monotonicity, fill endpoints, nonfinite inputs, and text
round trips. DSP tests separately cover advanced signed and audio-rate uses.

Sampler and Granular add four parameter identities: Sample end (0–1), Grain size
(5–500 ms), Density (1–100 grains/second), and Position spread (0–1). They reuse
Trigger, Position, Speed, Semitones, Loop, Reset, Gain, and Granular Gate. Grain
size and density use nonlinear scrubbing; the full parameter audit covers these
alongside the existing controls.

## Live media

PICTURE and TEXT FX: Frame rate 0.25–30 updates/s, Feedback 0–1,
Freeze 0/1, Reset rising edge, Position 0–1, Speed −16…16 scans/s, Gain −16…16.
PICTURE: Y 0–1, Shift X/Y −1…1 (wrapped), Rotation −180…180 degrees,
Brightness −1…1, Contrast 0–4.
TEXT FX: Character shift −95…95 (rounded), Text scroll −256…256 (rounded),
Scramble 0–1. Transformation controls latch at frame boundaries; scan controls
remain at audio rate. Whole-media routes have no scalar amount/offset.

## MODAL resonator bank

Frequency: 20–4000 Hz. Material and Brightness: 0–1. Decay: 0.02–10 seconds
(60 dB), with per-mode multipliers 0.1–4, up to 40 seconds total. Mode ratios:
0.25–16; levels: 0–1. Mix and Reset: 0–1. Gain uses the common signed range.
Modes fade between 0.40 and 0.45 times sample rate; higher modes are muted.
