# Squigs guide

How each part of Squigs works. New here? Start with the [README](../README.md). For every module and its parameters, see the [cheatsheet](../CHEATSHEET.md) (F1 in the app).

- [Start](#start)
- [App window](#app-window)
- [Drawing and documents](#drawing-and-documents)
- [Direct canvas editing](#direct-canvas-editing)
- [Direct editing and UI controls](#direct-editing-and-ui-controls)
- [Patching](#patching)
- [Feedback](#feedback)
- [Sequencing on the canvas](#sequencing-on-the-canvas)
- [Keyboard, piano roll and stereo](#keyboard-piano-roll-and-stereo)
- [Sampler and Granular](#sampler-and-granular)
- [Effects and utility modules](#effects-and-utility-modules)
- [Drawable resonator bank](#drawable-resonator-bank)
- [Pictures, words and feedback](#pictures-words-and-feedback)
- [Files and local speech](#files-and-local-speech)
- [Triggered speech](#triggered-speech)
- [Local file library](#local-file-library)

## Start

Open **Squigs.app** and click **Play**. Playback starts stopped. Every Play starts the whole patch from the beginning, clearing sequencer positions, sample/speech playback, oscillator phases, filters, effect tails, random state, and media feedback history. The first start opens **Draw a sound**, a lesson in seven steps on a card at the bottom. It moves on when a step is done; **Skip this** moves on without. It opens only if there is no earlier session, recent sketch or recovered work, and any time from **Library → Examples**. Sequence sketches in the same list is a playable sequence: CLOCK drives a STEPS melody and envelope; a painted CURVE moves filter cutoff, and a divided clock resets that curve.

Use **Modules** in the sidebar for the searchable module list and **Settings → Keyboard & module guide** / F1 for the in-app reference. Space toggles playback on the canvas and types a normal space when a text field has focus.

Click the **red Record icon in the centered toolbar** to choose a file and start recording the live sketch, including parameter edits. Click its Stop icon to finish (hover to see elapsed time), or press Space to stop playback and save. Files are lossless 32-bit float stereo WAV at the output device’s sample rate. File writing runs on a separate thread; a buffer overflow or write failure is reported on screen. The full generated reference is [CHEATSHEET.md](../CHEATSHEET.md).

## App window

The supplied Squigs waveform icon is used in the macOS app bundle and the centered title bar. The title bar displays the project title and a dot when the sketch has unsaved changes. Native macOS close, minimize, full-screen, and resizing controls are retained; drag the title bar to move the window.

The left menu is one panel with three tabs and, at its top right, Settings and a button that hides the menu. The same button beside the window controls brings it back on the tab you left. **Modules** lists every module in groups that fold; search by name, alias or sound, and click a row to place it. **Library** browses files, and its **Examples** hold boards and patch recipes. **Projects** contains new/open/save actions and recent sketches; **Settings** contains canvas, audio, and reference controls. Using the menu does not change the patch until you place something.

Sketches are saved as `.squigs` files. Sketches from before the rename (`.exaclibre`) still open: through Open, by dropping them on the window, or with `--open`. Saving one asks for a new `.squigs` name and leaves the old file as it was. On macOS you can also double-click a sketch in Finder or drop it on the Dock icon. Squigs shows one sketch at a time, so opening several opens the first and skips the rest. See [IMPLEMENTATION.md](../IMPLEMENTATION.md) for the current implementation compared with the Squigs product vision.

## Drawing and documents

- **Space**: play / stop, on the canvas; spaces type normally in text fields.
- **R / A / T / P / L**: rectangle, arrow, text, freehand, decorative line.
- **V**: select/move; Shift-click for multiple selection. Drag a selected rectangle's corner to resize it.
- **H**, H, middle drag, or scroll: pan. Command/Ctrl-scroll or pinch: zoom. **Shift+1**: fit.
- **Enter / double-click**: edit. **Enter**: finish; **Shift+Enter**: new line. **Escape**: cancel a drag or close editing.
- **Command/Ctrl C / X / V / D**: copy, cut, paste, duplicate. Internal connections and parameter targets are retained.
- **Command/Ctrl Z / Shift+Command/Ctrl Z**: undo/redo.
- **Command/Ctrl S / O / N**: save/open/new; Shift+Command/Ctrl S saves as.

The first nonblank line of a rectangle names its module. Parameters are typed on separate lines (`FREQ 220 Hz`, `TIME 120 ms`, `MIX 35%`). The original text and other notes are retained. Blue parameter ports have stable identities independent of text ordering, aliases, and module movement. Unrecognized labels remain drawings.

Projects use version 2 `.squigs` JSON, storing named source outputs and destinations, per-cable mapping and timing, geometry, and original text. This prototype intentionally does not load version 1 patches. Save/open and replacement actions check for unsaved edits. Documents are bounded to 384 MB / 10,000 elements; undo retains 100 snapshots.

## Direct canvas editing

New boxes open a text field inside the box. Type `sine`, `saw`, or `square` to create an oscillator. Double-click a module or press Enter to edit its text; Shift+Enter adds a line. Optional settings remain in the right-click menu. Blue parameter boxes pack against the module when shown or hidden.

`STEPS` (or `STEP SEQUENCER`) creates a rhythm grid: click a box to toggle it, or drag to fill/erase several boxes. Its main output carries the gated rhythm. `NOTE SEQUENCER` and existing `STEPS` patches with `VALUES` or `MODE NOTES` retain note/value sequencing; `PIANO ROLL` remains available.

Type `CURVE`, then drag inside its graph to draw a looping control curve with 256 samples. Connect its output dot to any blue parameter box to assign it, including several destinations. Frequency controls playback speed; patch Position to scan it or Reset to restart it. Text, curves and rhythm edits are saved with the patch and support undo.

## Direct editing and UI controls

- **Piano roll:** click an empty cell to add a note, drag its body to move it, and drag its right edge to change length. Double-click or Option/Alt-click a note to erase it; right-click offers Delete note. Shift-drag adjusts velocity. Note changes support undo.
- **Steps:** the white **+** at the bottom adds an independent gate row and a matching Row output (up to eight rows total). Click its cells to toggle gates. Added rows share Length, Clock, Reset, Position, Direction and Width with the first row; their pulses do not depend on the first row's enabled steps.
- **Clock:** click the Tempo field and type BPM, including decimals (for example `127.5`). The settings panel also uses BPM. Internal clock routing remains in Hz.
- **UI controls:** add **KNOB**, **FADER** (or SLIDER), or **TOGGLE** from Control & movement. Click/drag to adjust their 0–1 output, then drag their output to a blue parameter input. Set the cable's amount/offset to scale that range and use Replace mapping when the control should replace the parameter's base value. Duplicate and arrange controls to build a panel; add a `LABEL Cutoff` line in a control's text to give it a custom heading. Value chips also accept typed values.
- **Autosave:** unsaved work is copied in the background about every two seconds to `~/.squigs/recovery` (less often for sketches with very large files). After a crash or forced quit, the next start offers to recover or discard it. Recovered work has no file until you save it, so your own file is never overwritten without asking.
- **Recent sketches:** the Projects panel lists the last 12 sketches you opened or saved, latest first. A file that was moved or deleted drops off the list when you click it.
- **Volume and output:** Settings has a master volume (what you hear; recordings keep full level) and a choice of output device. Both are remembered. If the chosen device is unplugged, Squigs stops and moves to the system default; **Reconnect audio device** returns to it.
- **CPU meter:** while playing, the title bar shows the share of the available time the sound takes, and a red **Dropout** for a few seconds when a buffer came too late. Settings lists the five costliest boxes; click one to select and center it.
- **Recipes:** every recipe in **Library → Examples** has an **Insert patch** button. Click it, or drag it onto the canvas, to add the wired patch in free space. Undo removes it.
- **Signals on cables:** while playing, cables glow with the level passing through them and a dot runs along on triggers and sudden rises. Settings → **Cables show signals** turns it off.
- **One file:** a `.squigs` file contains the audio, pictures and other files you imported, so it opens and sounds the same on another Mac without the originals. (Text spoken by TTS is made by the Mac that plays it.)
- **Reopening:** closing the app records the current project in `~/.squigs/last-session.json`. The next launch opens that saved project, with a snapshot fallback if its file has moved. An explicit `--open` path, or a sketch opened from Finder, overrides the remembered project. The normal save/discard prompt still applies.

## Drawn lines as modules

A drawn line is decoration until a cable joins it to a module (**A**, then drag from the line to a box or from a box to the line). While it is connected it glows, shows its name, an output dot and a blue **+**. Removing its last cable makes it decoration again; its settings come back when you reconnect it. An arrow to a box that isn't a module, or to nothing, changes nothing.

- **Straight line: a fader.** Drag the dot along it. Its position, 0–1, is the output: up is more, or right for lines closer to level. Use the cable's Amount and Offset for other ranges. Moves are smoothed over 15 ms.
- **Waveform:** the drawing is one cycle, with Frequency and Gain. Where the pen went backwards, time goes on, so a circle plays as a full cycle; a line drawn right to left is read from its left end. If the ends don't meet, the last 3% leads back to the start. It is peak-normalized, without DC, and band-limited.
- **Motion:** the drawing plays left to right, bottom 0 to top 1, once per trigger; **Time** (5 ms–30 s) sets its length and it then holds its last value. **Loop** repeats it. Without a trigger cable it starts with Play. Retriggers and loop points are smoothed over a few milliseconds. Outputs: value, Phase and End.
- **Response:** the drawing shapes the sound going through it. Choose which in the inspector; a filter is the default.
  - **Filter:** left is 20 Hz, right 20 kHz, top 0 dB, bottom −48 dB. Minimum phase, no delay.
  - **Distortion:** left to right is the input from −1 to 1 (after Drive), bottom to top the output. Oversampled like DRIVE; delays low frequencies by 3.7 samples.
  - **Spectrum:** same axes as the filter, but the drawn balance replaces the sound's own instead of adding to it. Delays by 1024 samples (21 ms at 48 kHz).

  Where a response line passes the same point twice, the later part of the stroke counts.
- **Freehand line:** its cables decide. Only outputs: a **waveform**. A cable into its Trigger: a **motion**. Sound going in: a **filter**. A cable dropped on the line itself goes to Frequency if it carries a pitch, to Trigger if it carries a gate or trigger, and otherwise counts as sound. The inspector (double-click the line) can override the choice, also with a distortion, a spectrum or a set of partials.
  - **Set of partials:** the height sets the levels of 64 partials of Frequency, the first at the left end, the lowest point silent.

## Frames

- Draw one with **F**, or select boxes and press **Cmd/Ctrl+G**. Whatever lies completely inside belongs to it. Take it by its name or its edge: it moves, copies and deletes with its contents. Its inside still belongs to the boxes.
- **C** closes the selected frame into one box and opens it again; so does its right-click menu. Cables that cross it become ports. A port stays when its cable goes; parameter ports are dragged like any blue box.
- A cable dropped on a closed frame goes to the nearest input port. To add a port, open the frame and lay a cable across its edge.
- **Poly voices:** double-click a frame and set Voices to 2–8. A KEYBOARD or PIANO ROLL outside it then plays it as that many copies, one per note: cables from its Pitch, Gate, Trigger and Velocity carry each copy's own note, all other cables reach every copy, and what comes out is added up. Anything that changes the pitch on the way, like TRANSPOSE, belongs inside the frame. When all voices are taken, a released one or else the oldest fades out in 3 ms for the new note. A copy without a note that has been silent sleeps and costs next to nothing.
- **Your own modules:** right-click a frame and save it to your modules. Write its name in any box, or click + beside it in the module list, and a copy comes in. The sketch keeps that copy: it opens without your library, and replacing the module later doesn't change it. A name that belongs to a built-in module is refused. The files are ordinary sketches in `~/.squigs/modules`.
- Frames change how a sketch looks, never how it sounds. Frames can hold frames.

## Patching

Every module output is the same kind of signal. There are no audio-versus-control routing restrictions. You can listen to an LFO, use an oscillator to modulate a parameter, or split one source between both roles. LFO and OSC share the same frequency range, including negative frequencies.

1. Drag from a module's **white output dot**, or press **A** and drag from its body.
2. Drop on a module **body** to feed its signal input. White cables show these connections.
3. Drop on a **blue parameter box** to modulate that exact parameter. Green dashed cables show these connections.
4. Drag a blue box horizontally to scrub its base value; hold Shift for fine adjustment. Double-click to type a value directly on the canvas (for example `120 ms`). Enter commits; Escape cancels. Double-click a cable to set its destination, signed amount, offset, units, and feedback timing.
5. Select a cable and drag either endpoint to repatch it. Drag the middle handle to change its curve.

All supported continuous parameters are exposed, including defaults. Multiple cables sum at signal and parameter inputs; duplicate cables are retained. Modules without a body input (OSC, LFO, NOISE, DC, CLOCK, ADSR) use their named parameter boxes. Unsupported connections appear in red and produce a routing warning instead of silently changing meaning.

Linear parameter inputs use `base + sum(source × amount + offset)`. Choose **Replace base** to omit the destination’s base while still summing all incoming contributions. Frequency and cutoff can also accept explicit octave cables: `(base + summed Hz contributions) × 2^(summed octave contributions)`. Amount and offset apply to every cable. No automatic polarity conversion occurs. Base edits are smoothed over approximately 15 ms; external modulation is evaluated independently every sample.

For envelope-controlled amplitude, set VCA **Gain base to 0** and patch ADSR to **Gain** with amount 1. Negative gain inverts a signal. Gates open at a signal value of 0.5. ADSR uses its Gate input when connected, otherwise the G key / keyboard gate latch. HOLD captures on a rising Gate crossing when connected; otherwise it uses its own rate. Gates accept audio just like any other signal.

## Feedback

Self-feedback, cross-modulation, nested loops, and larger networks are supported. A cycle-closing connection automatically reads the previous sample and displays **z⁻¹ · 1 sample** on the canvas. In a cable's inspector:

- **Auto** chooses a causal boundary when needed.
- **1 sample** explicitly delays that cable.
- **Prefer live** prioritizes that cable for immediate processing. A fully immediate cycle still requires a delay and reports the conflict.

Set a different cable to **1 sample** to move the boundary. There is no implicit feedback attenuation, saturation, or ±1 cable-amount cap. DELAY's internal feedback is also signed and uncapped. Use GAIN, CLIP, or DRIVE explicitly when you want those effects. Nonfinite numeric results reset to zero. Final DC removal (5 Hz) and the peak limiter (above −1 dBFS only) come after the internal OUT signals, so they do not alter an OUT feedback connection.

This is a causal sample-based graph, without an implicit zero-delay algebraic loop solver. DELAY has up to two seconds of allocated memory. Frequency, filter stability, time, mix, threshold, and bit-depth parameters retain their DSP-domain bounds. Available CPU and memory determine practical graph size; there is no fixed 128-module cap.

## Sequencing on the canvas

- **STEPS** has independent Value, Gate, Trigger, Phase and End outputs. Drag its bars to paint values, double-click a bar to type a note such as `C3`, and Alt-click to toggle a rest. Its inspector adds probability, up to eight ratchets and glide per step.
- **CURVE** is a drawable, looping function. Patch Position to scan it with any signal, including another sequencer or an oscillator. Raw and Hz modes output literal values; Notes converts MIDI note values to Hz.
- **CLOCK, DIVIDER, MULTIPLIER, SWING and GATELENGTH** let timing become part of the patch. Clock outputs can feed parameters, audio or other clocks. External multiplier timing is learned after two edges; it cannot predict a sudden tempo change.
- **QUANTIZER, MULTIPLY, COMPARE and SWITCH** turn signals into melodies, products, decisions and routes. Quantizer Raw mode accepts/returns MIDI numbers, Notes accepts MIDI and returns Hz, and Hz accepts/returns Hz.

STEPS runs internally at Frequency steps per second until Clock or Position is patched. The first external rising edge plays step 1. Position overrides Clock, scanning 0–1 across the pattern; Reset wins a simultaneous clock edge. Direction reverses traversal. Trigger and End are one-sample pulses. Stop resets the patch; Play always starts from the beginning. Restart also clears the entire patch’s runtime history. Patterns support up to 32 steps/points.

New Notes/Hz pitch connections from STEPS, CURVE or QUANTIZER to Frequency/Cutoff default visibly to **Replace base, amount 1**, so the destination follows the selected pitch. Other cable mappings remain editable. Every named output supports feedback and independent routing.

## Keyboard, piano roll and stereo

Open **Library → Examples → Keys, notes & stereo**, then press Play. The piano roll plays on the right; select the keyboard and hold **A W S E D F T G Y H U J K O L P ;** to play on the left. Mouse keys work too. Typing into text fields releases the performance keys. The keyboard uses last-key priority. The roll supports eight simultaneous voices; its original main outputs retain latest-starting-note priority for existing patches.

Add **KEYBOARD**, **PIANO ROLL**, **PAN**, **TRANSPOSE**, or **COMPRESSOR** from Modules. Keyboard and roll provide **Pitch Hz**, **Gate**, **Trigger**, **Velocity**, and **Raw MIDI** outputs. Patch Pitch to OSC Frequency (new connections use Replace with amount 1), Gate to an envelope or LPG, and Trigger to a sample's Trigger input. They produce controls; an oscillator or sample produces the sound.

In the piano roll, click to add a note, drag its body to move it, drag its right edge to change length, Shift-drag vertically to change velocity, and Option/Alt-click to erase. **−12 / −1 / +1 / +12** buttons transpose by octaves or semitones without rewriting notes; the Semitones parameter also accepts modulation (±48). Each **V1–V8** column exposes **Hz**, **Gate**, **Trig**, and **Vel**: connect each voice to its own oscillator and envelope/LPG. Sustained notes stay on the same voice; if more than eight notes overlap, extra notes wait for a voice to become free. Root changes the two-octave pitch view. Length sets 1–32 columns; Rate is columns per second. An external Clock advances one column per rising edge and waits for its first edge. Reset returns to the beginning; Position scans the timeline. Notes, lengths, velocities and rests are saved with the patch and support undo.

PAN has a draggable constant-power slider (−1 left, 0 center, +1 right). Its **Stereo** output carries both sides; patch its Left/Right outputs through two effect chains into OUT's Left input / Right input to treat them differently. Mono sources play equally through both speakers. Mono output devices receive a downmix.

### Stereo cables

A cable that carries left and right is drawn as a **double line**. Nothing has to be set for that: sound becomes stereo where it starts with two sides (PAN, or AUDIO, SAMPLER and GRANULAR with a two-channel file), and stays stereo through filters, effects, distortions, dynamics, VCA, GAIN, MIX and CROSSFADE, as far as it leads to OUT. Such a box then works on each side for itself and costs twice as much; everything else stays mono and costs what it did. Where a box can't keep the sides apart, and at parameters, the middle (their mean) goes in. COMPRESSOR and NOISE GATE act on each side for itself, so a loud left side doesn't turn down the right.

Sketches saved before stereo cables existed keep sounding as they did: their cables carry the middle. Select one and tick **Keep left and right** in the inspector, or draw it anew, to let it carry both sides. Untick it to make any cable mono. A file with more than two channels plays mixed to mono.

TRANSPOSE shifts a pitch signal in Hz by semitones (+12 doubles it); it does not pitch-shift recorded audio. COMPRESSOR adds threshold, ratio, attack/release and makeup gain. Threshold is linear amplitude; 0.25 is about −12 dBFS. It has no lookahead, so fast transients can pass.

Blue **+** buttons are centered on each module and sit above the displayed or ghost parameter stack.

## MIDI

Every connected MIDI device plays every KEYBOARD while the transport is running, with velocity and last-note priority; a note played with the mouse or the computer keyboard takes over while it is held. Unplugging a device releases its notes. Devices can come and go; Settings lists them. Sustain pedal, pitch bend and channel selection are not handled.

To move a control with a knob, open the inspector of a KNOB, FADER, TOGGLE, SLIDER or fader line, click **Assign a MIDI knob** and turn the knob. The sketch remembers the controller and its channel, on any device. A turn is one undo step.

## Sampler and Granular

Add **SAMPLER** or **GRANULAR** from Modules → Sources, then drop an audio file
onto its box. Dropping a different audio file onto either module—or an existing
AUDIO FILE box—replaces the sample while keeping its ID, cables, controls, and
layout. Undo restores the previous audio. Files are decoded in the background and
embedded in saved projects; the original files are never changed.

SAMPLER plays a single voice. Position and Sample end select a region (0–1 of the
file); Speed changes playback rate and reverses when negative; Semitones shifts
pitch. Loop repeats the region. A patched Trigger waits for a rising edge and
restarts the voice; Reset also restarts. Without a Trigger cable it plays when
transport runs. End emits a one-sample pulse when the region finishes or wraps.
If End is at or before Position, the region is limited to one source sample.

GRANULAR plays up to 32 overlapping Hann-windowed grains. Grain size spans
5–500 ms; Density spans 1–100 grains/second. Position chooses the grain center,
Spread scatters starts over a fraction of the file, and Semitones shifts grain
pitch independently of scan Speed. Speed 0 freezes the scan for sustained
textures; negative Speed scans backward. Grain reads wrap around the source.
Gate below 0.5 stops new grains and lets existing grains finish. Trigger and Reset
restart the cloud. Loop repeats the scan; without Loop it stops launching grains
at the file boundary. Overlapping grains are normalized, and excess grains are
skipped when all 32 slots are occupied. Both instruments play two-channel files in
[stereo](#stereo-cables) and use linear interpolation, not multisample banks.

Open **Library → Examples → Samples & grain clouds** for an embedded plucked
phrase played through both instruments. Drop your own recording onto either box
to keep the patch and change its sound.

## Effects and utility modules

**PHASER**, **FLANGER**, **CHORUS**, and **REVERB** are available in Modules or by typing their names in a box. Patch `OSC → CHORUS → REVERB → OUT` to start. PHASER sweeps four all-pass stages; FLANGER sweeps a short delay; CHORUS blends three delayed voices; REVERB adds a diffused, damped tail.

For the modulation effects, Rate controls speed, Depth controls sweep amount, and Mix blends dry/wet. Phaser Cutoff sets the sweep center. Flanger Time spans 0.1–20 ms; Chorus Time spans 5–50 ms. Their signed internal Feedback is bounded to ±0.95 for stability. Reverb Release sets nominal low-frequency decay (0.05–10 seconds to −60 dB), and Cutoff controls high-frequency damping. All four have Gain and support parameter cables. Fed [stereo](#stereo-cables), they process both sides. Delay memory is prepared outside the audio callback.

The latest additions are **TREMOLO** (rhythmic amplitude modulation), **NOISEGATE** (smoothly suppress quiet signals), **DCBLOCK** (remove offsets inside patches), **MIN** and **MAX** (combine two signals by their smaller/larger value), and **WRAP** (wrap overdriven waves for digital harmonics).

Try `OSC → TREMOLO → OUT`, with `RATE 4` and `MIX 0.75` on TREMOLO. Mix controls tremolo depth. MIN/MAX take A through the body and B through the blue B input. DCBLOCK defaults to 10 Hz; NOISEGATE uses a linear amplitude threshold and attack/release times. All six are searchable in Modules and documented in F1.

Type these names into a box, or find them under **Modules** in the sidebar:

- **LPG**: low-pass gate with continuous Gate control, brightness, attack and ringing release.
- **APF**: first-order all-pass filter for phase shifting; mix with the dry signal for cancellation.
- **MIX / MIXER / MIX4**: four-channel mixer. The body is input A; B, C and D have blue input boxes, with individual signed levels and a master Gain. Existing body-only mixes retain their sound.
- **COMB**: feedback comb resonator with damping, delay time and dry/wet mix.
- **XFADE**: linear crossfader between the body input and B input.
- **FOLLOWER**: turns audio amplitude into an envelope with separate attack and release.
- **REDUCE**: sample-rate reduction, complementing CRUSH's bit reduction.
- **RANDOM**: independently seeded stepped random voltage; Rate controls how often it changes.
- **OFFSET**: scale and offset any signal (`output = input × Gain + Value`).

For a pluck, patch `OSC → LPG → OUT`, then `CLOCK → GATELENGTH (TIME 5 ms) → LPG.Gate`. Leave LPG Gate at 0 and adjust Release. For the mixer, patch audio to its body or B/C/D input boxes with cable amount 1; adjust A/B/C/D levels. F1 includes more recipes and all parameters.

## Drawable resonator bank

Open **Library → Examples → Imaginary materials · resonator bank**, then press
**Play**. Short noise bursts strike an eight-mode object. Add **MODAL** from
Modules → Filters to process any audio source, including samples or TTS.

- Drag a peak horizontally to tune its base ratio (0.25–16×), and vertically to
  set its level (0–1). Shift-drag vertically to change its decay multiplier
  (0.1–4×). Hover a peak to see its resulting frequency and decay time.
- **Frequency** sets the base tuning (20–4000 Hz). **Material** stretches mode
  spacing from the drawn ratios at 0 toward metallic, inharmonic ratios at 1.
  **Brightness** opens upper modes; **Decay** is the 60 dB ring time, 0.02–10 s,
  multiplied by each mode's individual decay. These controls all accept cables.
- **Mix** blends dry and resonant audio; **Gain** sets output level. A rising
  **Reset** clears the ringing. Stop/Play starts the bank from silence.
- Right-click for exact per-mode Ratio, Level and Decay × values and **Restore
  harmonic profile**. Each drag is one undo step; saved projects and copies
  retain the profile. Editing other modules preserves the ringing tail.

MODAL requires an excitation input. Use a brief noise burst for strikes, or feed
speech and recordings through it for resonant coloration. Sustained tones near a
mode can ring loudly; use Gain to balance the result. The bank has
smoothed profile edits and eight fixed modes. Modes fade out between 40–45% of
sample rate and are silent above that range. Material applies
`audible ratio = drawn ratio ^ (1 + 0.5 × Material)`; Brightness tilts mode levels
without changing their decay times. This is an original modal filter inspired by
SuperCollider's resonator banks, with no SuperCollider runtime dependency.

Labels accept `PARTIAL index ratio level decayMultiplier`, with indices 1–8.
`RESONATOR BANK` and `KLANK` are aliases for MODAL; the existing `RESONATOR`
alias continues to mean COMB.

## Pictures, words and feedback

Open **Library → Examples → Pictures, words & feedback**, then press **Play**.
The left picture controls oscillator pitch; the oscillator's amplitude feeds back
into picture brightness. Mutating text changes its rotation, and blue values
scramble the text. On the right, whole-picture cables turn the image into
characters and those characters into a colored pattern.

Drag a PNG/JPEG or UTF-8 text file onto empty canvas to create **PICTURE** or
**TEXT FX** automatically, with Feedback, Freeze, and Frame rate controls shown.
Library file drops and Projects → Import files… use the same behavior.
You can also add these modules from Modules, or type their names in a box.
Drop a PNG/JPEG or UTF-8 text file onto either module to replace its source while
keeping cables and controls; Undo restores it. PICTURE starts with a color grid.
TEXT FX has an editable words field when no file is attached. Original files and
embedded source bytes remain untouched.

- **PICTURE:** Shift X/Y wrap the picture, Rotation turns it in degrees,
  Brightness adds light, and Contrast changes the range. Light / Red / Green /
  Blue outputs scan the transformed picture at Position and Y.
- **TEXT FX:** Character shift rotates printable ASCII (other Unicode scalars
  shift safely); Text scroll rotates character positions; Scramble reorders
  them. The main output is the scanned character code divided by 127, clamped
  to 0–1. Raw provides its Unicode code. Whitespace below code 32 is retained.
- **Feedback:** 0 transforms the input afresh; 1 transforms the previous result
  again. Pictures blend the input with the previous frame before transforming;
  text chooses previous-result characters in proportion to Feedback.
- **Frame rate:** 0.25–30 transformations per second. Each iteration supplies
  one step of feedback memory (roughly 4 seconds to 33 ms). The audio outputs
  scan the latest completed result at audio rate; transformation controls are
  sampled once at the start of each iteration.
- **Freeze:** set to 1 to hold a module's result and automatic scan; set to 0
  to resume. A patched Position can still read other parts of a frozen medium.
  Reset takes a rising pulse; the toolbar's Restart restores all original seeds.

Connect a picture/text **main output to a live module body** for a whole-media
route. Picture → TEXT FX maps a 16×16 brightness scan to ` .:-=+*#%@` characters;
text → PICTURE draws colored patterns from character bits. The conversion is
shown on the cable. Each live module accepts one whole-media input, which
replaces its local source; it latches the latest complete source at its own
frame rate. You can connect these routes in loops, including self-loops.
Whole-media cables do not apply scalar amount/offset or one-sample timing.

Connect to a **blue control** to use ordinary numbers instead. Numeric outputs
dropped on a PICTURE body target Brightness; on TEXT FX they target Character
shift. Double-click a cable to adjust its interpretation and scaling. Click **+**
to reveal additional controls. Main/Raw text outputs can drive TTS's numeric vowel
input; full live sentence-to-speech synthesis is not part of this increment.

Live pictures use a working image of at most **64×64 pixels**; live text uses the
first **256 Unicode characters**. The canvas shows the same committed result
that the signal outputs read. Save stores source data, transformation settings,
and wiring; reopening starts from the source, not a captured evolving frame.
Existing IMAGE FILE and TEXT modules keep their previous behavior. Offline WAV
rendering also runs these feedback loops, without an open UI.

## Files and local speech

Open **Library → Examples → Anything into sound · speech demo**, wait for local speech preparation, and click **Play**. Double-click the TEXT box to change its words. You can also draw `TTS` and add a `SAY Hello world` line.

Drop a file on the canvas, or choose **Projects → Import files…**. This first subset decodes WAV, AIFF, MP3, FLAC, Ogg/Vorbis, AAC/M4A, PNG/JPEG, and UTF-8 text. Other formats, including video and MIDI, are preserved and displayed as raw bytes. Sources are embedded in the project (128 MB per import, 256 MB total source data; two-channel audio plays in [stereo](#stereo-cables); decoded audio is limited to 32 million frames, about 12 minutes at 44.1 kHz); originals are untouched. Imported previews can be resized or collapsed in the inspector.

Click the blue **+ above a module** to reveal ghost controls in place. Click a ghost to show it, or a checked control to hide it; click **−** or the canvas to finish. **Command/Ctrl-drag** a blue parameter box to move it. Hidden parameters keep their values and routes. Existing patches retain their exposed controls.

New connections to generator bodies receive an explicit parameter target. Image brightness can drive OSC frequency; a signal can scan an image's Position and Y position; text characters produce Unicode values. Double-click a cable to choose direct numbers, bipolar mapping, MIDI-note-to-Hz, gate threshold, normalized vowel index, or **Text → local speech**. The CONVERT module exposes the numerical adapters as a reusable block. Connection conversions precede amount/offset; speech connections prepare the full text at document rate.

TTS uses the installed macOS Fred voice for intelligible text speech, prepared on a worker thread. Frequency 120 is the original pitch; Speed 1 is the original pace. A small granular reader permits independent pitch/rate experiments. Numeric sources instead control a five-vowel formant primitive: 0 AH, 1 EH, 2 EE, 3 OH, 4 OO. Formant shift, Voicing and Breathiness apply only in numeric vowel mode. No cloud service is used. The speech primitive is opaque, not an editable composite. Text speech is macOS-only, limited to 2,000 characters and 32 cached utterances per session; numeric vowel synthesis is portable.

Video/MIDI decoding, spectral analysis, arbitrary structured-data transformations, consonant/phoneme sequencing, and macro mappings for frames remain future work. Universal conversions currently operate on explicit scalar views and complete text-to-speech routes; this is not yet a general event/video graph.

**One-shots:** connect `CLOCK → audio-file body`, or patch any rising gate into its **Trigger** control. The automatic clock interpretation enables one-shot playback and waits for each trigger. Reset restarts a clip; negative Speed reverses it. Waveform previews are cached during import.

**TTS input:** plain canvas text can connect directly to a TTS box. Double-click a TEXT or TTS box for a dedicated words field; plain words below a TTS label also work. Incoming text replaces the TTS box's local fallback text. Text changes restart the prepared utterance.

**Visual controls:** new ADSR modules show draggable A/D/S/R envelope handles; new MIX modules have four signed faders. Existing compact modules can be resized or opened once to expand their visual controls. The faders span −2…2, with a unity mark; exact values and larger gains remain editable in the inspector.

## Triggered speech

Write `TTS` with a `SAY hello` line, reveal its blue Trigger input with +, and patch a clock, step gate or keyboard Trigger output into it. With Trigger connected, speech waits for a rising crossing of 0.5, plays once, and stops. A new pulse restarts the phrase immediately; a held-high input does not repeat. Reset can also restart it. Unpatched speech retains its Loop setting. Press Play to run the patch.

The top toolbar includes labeled tools, Play/Stop, recording and Restart. Labels collapse to shortcuts in narrow windows. The sidebar hamburger or Close button hides the entire sidebar, including its icon rail; **Menu** in the title bar restores the last section. Drag the sidebar edge to resize menus; the library shows truncated filenames with full paths on hover.

## Local file library

**Library → Files** browses folders on your computer. Use Back/Forward/Up, enter a folder path, choose Folder…, or jump to Home, Desktop, Downloads, Documents, Music and mounted volumes in Places. Double-click a folder to enter it. Filter searches filenames in the current folder; hidden files are optional. Refresh updates the listing after external file changes.

Select a file to preview it: PNG/JPEG images, readable text, audio waveforms with duration and automatic playback on a single click (Listen/Stop is also available), or a raw-byte preview for other formats. **Quick Look** opens the macOS preview for formats such as PDFs and videos. Audio preview stops when you select another file, navigate away, close Library, or reach the clip's end. It is separate from patch playback and recording.

Drag a file from the list onto the canvas to import it at the drop location, or use **Add to canvas**. Import uses the existing background decoder and creates an undoable embedded asset; source files are not moved or changed. Preview/import supports files up to 128 MB and decoded audio up to 32 million mono frames. Quick Look can preview larger files. Folder listings are nonrecursive and capped at 10,000 entries; inaccessible folders show a readable error.

Example boards and patch recipes remain under **Library → Examples**. Among the boards are Drawn sounds and Drawn timbres (lines as waves, motions, filters, faders, partials and wavetables), Synth and filters, Boxes in boxes (frames), Poly voice and Left and right (stereo).
