# Squigs implementation status

The supplied project vision is the product direction. This increment adds the requested application shell, reusing the existing editor, catalog, project operations, and audio engine.

| Concept | Existing implementation / remaining work |
| --- | --- |
| Sketch canvas | Implemented: boxes, text, arrows, freehand and decorative lines; pan, zoom, selection, resizing and ink colors. |
| Live synthesis | Implemented: 43 primitive DSP modules, sample-rate modulation, signed routing, explicit parameter mappings, causal feedback, nonfinite recovery and speaker protection. |
| Editing and documents | Implemented: undo/redo, copy/paste, duplication with internal routes, version 2 save/load and unsaved-change confirmation. |
| Universal boxes | Partial: compact labels and inspectors exist. Frames group boxes, nest, and close into one box with ports. Frames can be saved by name as modules of your own. There are no macro mappings. |
| Minimal parameters | Missing: all supported parameters are currently shown. Selective exposure, movable parameter boxes, and a blue + need a stable presentation model independent of DSP values and cable endpoints. |
| Drawing activation | Partial: unrecognized shapes/text remain decorative, but a recognized box label creates a module immediately. Deliberate activation and connected circle/line/rectangle controls are not implemented. |
| Flexible routing | Implemented for scalar audio/control signals and named outputs. Keyboard instruments, pitch/gate/velocity bundles and bundle expansion are missing. |
| Friendly names | Partial: fixed aliases and catalog search exist; fuzzy suggestions, custom aliases and broader natural-language names are missing. Typed text is retained. |
| Instruments and recipes | Partial: playable example boards and written patch recipes exist. Editable composite kick/snare/synth presets, reusable custom instruments and macro mappings are missing. |
| Visual controls | Implemented for step patterns, curves and scopes. Optional ADSR/mixer visual editors remain future work. |
| App shell | Added: Squigs app/icon packaging, macOS full-size content with native window buttons, centered logo/project title and dirty indicator, collapsible Modules/Library/Projects/Settings sidebar, responsive toolbar placement. |

## Next architectural increments

1. Add backward-compatible module presentation state: parameter visibility and offsets, with collapsed/expanded views that leave parameter IDs and sound unchanged.
2. Define explicit drawing activation and reusable scalar control behavior without changing decorative shapes implicitly.
3. Add composite definitions with stable internal IDs, named ports and mapped macro parameters; preserve them through history, copy/paste and serialization.
4. Build reusable instrument recipes and nested modules on that foundation, then add bundled musical signals and alias suggestions.

The app-shell update did not change the DSP graph or project schema; the user-facing macOS bundle is `Squigs.app`. The crate, bundle identifier and file extension were renamed to Squigs in 0.11.0 (see below).

## File and speech test build (0.4)

Added embedded immutable assets with background imports; WAV, PNG/JPEG and UTF-8 decoders; raw-byte fallback for every other file; waveform/image/text/hex previews; Position/Speed/Loop and image Y controls; explicit serialized cable conversions; portable CONVERT and vowel/formant primitives; local macOS Fred text speech prepared on a bounded worker queue; blue + visibility and movable parameter chips. Existing project data defaults preserve legacy behavior.

The former “minimal parameters missing” row is now partially implemented: visibility and chip placement work, with stable routes while hidden. Composite modules are still missing. Typed source descriptors currently cover audio, scalar signals, text, images and bytes. Video/MIDI/structured event decoding, dynamic text transformation and custom composite saving remain extension work. This build intentionally identifies those formats as raw bytes rather than presenting fake decoded previews.

## Test feedback fixes (0.4.1)

Plain canvas text activates as a text source only when connected, and TTS accepts ordinary words directly or in a dedicated inspector text field. Editing no longer consumes spaces as transport commands. Incoming text replaces local fallback words, and changed utterances restart.

Audio decoding now includes WAV/AIFF/MP3/FLAC/Vorbis/AAC/M4A with up to 128 MB source files and 32 million decoded mono frames. Waveforms are cached outside the callback. Trigger connections wait for a rising edge and retrigger one-shot playback. The project embedded-source limit is 256 MB (384 MB JSON ceiling).

ADSR envelope handles and four signed MIX faders edit the existing parameters with undo support. The + above each module reveals in-place ghost parameters; visibility toggles preserve their positions and sound. Common UI ranges, percentage/time/frequency formatting, low-rate frequency scrubbing and scalar controls have explicit bounds.

## Instruments and stereo (0.5.0)

Added KEYBOARD, PIANO ROLL, PAN, TRANSPOSE and COMPRESSOR. Keyboard performance is a packed atomic note/velocity snapshot shared with the audio engine; note releases never modify saved documents. Piano notes are bounded, immutable Arc data prepared from readable NOTE lines, supporting durations, velocities and explicit empty patterns. Existing sample-accurate sequencer timing drives the eight-voice roll. Fixed voice slots retain sustained notes and expose Hz/gate/trigger/velocity; the legacy main outputs keep latest-note priority. Semitones applies to all pitch outputs. Canvas ±1/±12 controls are undoable.

PAN stereo pairs are preserved on a direct main-output connection to OUT; scalar routes and independent Left/Right outputs retain explicit semantics. OUT has additional left/right signal inputs. Device output and live/offline WAV writers preserve stereo with independent final DC removal and speaker protection. Capture queues whole stereo frames so an overflow cannot swap channel alignment. Mono patches are duplicated equally, preserving prior output behavior.

Canvas interactions support piano note creation, movement, resizing, velocity editing and deletion with one undo record per gesture; keyboard performance does not change history. Root controls the pitch viewport. The blue plus now shares the module horizontal center and clears the parameter stack. Library includes a playable Keys, notes & stereo board. Keyboard and roll are monophonic, not polyphonic voice allocation.

## Local file browser (0.6.0)

Library now defaults to Files with navigation history, parent navigation, editable location, folder picker, Places, filtering, refresh and hidden files. Directory scans and asset decoding run on a bounded worker queue; generation IDs discard stale replies from earlier selections. One preview/texture is retained. A single click automatically auditions decoded audio; repeated clicks reuse the loaded sample and replay from the start. Cancelled generations cannot start delayed playback after the browser is hidden. Audio audition owns a separate output stream and stops on navigation, selection changes, sidebar close or clip completion. Quick Look is an explicit macOS preview action.

File-row drag payloads are accepted only on the canvas and passed to the existing background import/history path at the drop coordinates. Preview does not mutate a project. Regular-file checks avoid treating folders or device files as streamable assets. Example boards and recipes remain in an Examples tab. Browser navigation and preview/decode/drop/undo behavior have fixture tests.

## Live pictures, text and cross-medium feedback (0.8.0)

Added PICTURE and TEXT FX with serialized parameters, whole-media cable conversion,
file replacement, canvas previews, catalog entries and a playable example. Image
operations include wrapped translation, rotation, brightness/contrast and temporal
feedback. Text operations include character shift, cyclic scroll, deterministic
scramble and character feedback. Whole-image → text uses a 16×16 ASCII luminance
scan; whole-text → picture uses colored character-bit patterns. Scalar outputs
read the exact completed frames shown on the canvas and can modulate any existing
parameter. Frame rate controls the update interval and feedback iteration time.

Working frames are bounded to 64×64 pixels / 256 Unicode scalars, allocated during
graph preparation. Transformations are spread across samples with at most 16 cells
per sample; complete input frames and parameter values are latched for an iteration.
An output swaps only when a whole frame is complete. Bounded preview queues never
block audio; UI textures and strings are built on the UI thread. Audio tests verify
zero allocations and deallocations during live playback and restart. Offline render
uses the same engine. Audio signal loops retain their one-sample causal boundaries;
whole-media loops latch completed frames at the destination update rate.

Freeze holds frame construction and automatic scanning; Reset restores the seed.
Unrelated graph edits preserve evolving state, while source changes replace it.
Project saves retain sources/parameters/routes, not runtime frame snapshots. Full
live sentence-to-speech, word-level linguistic transforms and high-resolution video
processing remain future work. Existing static media and speech behavior is preserved.

## Automatic live media imports (0.8.1)

New image and UTF-8 text imports create PICTURE and TEXT FX directly, using
their preview sizes and exposing Feedback, Freeze and Frame rate. OS drops,
Library drops and file-picker imports share this path. Replacing a source on an
existing module preserves its kind, settings and wiring. Existing saved static
image/text modules retain their behavior.

## Restart on every Play (0.8.2)

Transport now uses Play/Stop. Stop requests a complete reset; every transition to
Play requests another reset atomically with the play state. Quick Stop/Play
changes between audio buffers cannot skip the reset. Starting recording during
playback leaves playback uninterrupted; recording from stopped starts at zero.

Reset clears oscillator and modulation phases, RNG seeds, filters, envelopes,
sample/sequence/speech positions, delay and effect buffers, scalar feedback
history and all live media frames. Parameters, sources and wiring are retained.
Buffers clear in place with no audio-thread allocation or deallocation. Regression
tests compare restarted output and media frames against a fresh engine across
the catalog and the sequencing, sample and media feedback example boards.

## Drawable modal resonator bank (0.10.0)

Added MODAL with eight independently editable frequency ratios, amplitudes and
60 dB decay multipliers. Frequency, Material, Brightness, Decay, Mix, Reset and
Gain have named, patchable parameter ports. Material stretches mode spacing;
Brightness applies a spectral tilt. Each mode is a damped complex rotation with
unit-energy excitation; changing frequency cannot destabilize the homogeneous
state. Modes near Nyquist fade out, and out-of-band modes are cleared. Fixed
arrays and graph-prepared state keep rendering and restart allocation-free.
Profile edits smooth over 10 ms; external parameter modulation is per sample.

Canvas peak drags edit tuning/level; Shift-drag edits decay. The inspector allows
exact values and restores the harmonic profile. PARTIAL lines preserve the
profile through the existing project schema, clipboard and history. Existing
RESONATOR labels retain COMB semantics. The Imaginary materials example uses
short gated noise bursts and ships with a standalone project and WAV preview.

## Rename to Squigs (0.11.0)

The crate and binary are now `squigs`, the bundle identifier is `com.spacekidlabs.squigs`, and sketches are saved as `.squigs`. The project schema is unchanged (version 2 JSON). Legacy `.exaclibre` files still open through Open, drag-and-drop and `--open`; saving one asks for a new `.squigs` name so the old file is left intact. Dropping a `.squigs` or `.exaclibre` file on the window now opens it as a sketch (after the unsaved-changes prompt) instead of importing it as media. Both extensions are registered as document types in the app bundle. Copy/paste between windows uses a `squigs-clipboard:` prefix and still accepts the old prefix. Session state stays in `~/.squigs`.

## Bundles

A `.squigs` file already is a bundle: imported files are embedded (base64, up to 256 MB), and `tests/bundle.rs` checks that a sketch opens and renders identically after the originals are gone. The "bundled musical signals" named as future work above are pitch/gate/velocity in one cable, which is a different thing.
