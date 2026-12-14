# Changelog

## 0.12.0 (not released yet)

- **One top bar.** Drawing tools and the ink sit in one pill in the middle of the title bar; play, record, restart, time and a level meter sit on the right. The sketch's name and whether it's saved sit on the left.
- **Mac-style left menu.** A rail with Modules, Library and Projects; pinned modules on top (right-click a module to pin or unpin it), one category open at a time, and a list of categories with counts.
- **Thin parameter lines.** Each parameter is a label, its value and a thin line that fills to the value, green when something is wired into it.
- **New app icon** (the name, handwritten) and an **About Squigs** sheet: click the S in the title bar, or Settings ▸ Help ▸ About Squigs.
- The interface text is set in Inter.

## 0.11.0

- **One left menu:** Modules, Library and Projects are tabs of one panel with compact rows, groups that fold and a search for the examples. Click a module's row to place it; its help opens beside the menu.
- **The Poly voice board** opens with its piano roll at full size.
- **Autosave and crash recovery.** Unsaved work is copied in the background about every two seconds to `~/.squigs/recovery`. After a crash or forced quit, the next start offers to recover or discard it. Your own sketch file is never written: saving recovered work asks for a place and a name.
- **Recent sketches** in the Projects panel.
- **Master volume and choice of output device** in Settings. Recordings are taken before the volume.
- **Clean output.** The always-on soft clipping is gone. The output is now what the sketch makes, with a look-ahead limiter that acts only above −1 dBFS and adds 1.5 ms. **Old sketches get louder:** quiet ones by 5.2 dB (the old output scaled everything by 0.55), loud ones by up to 4.2 dB, without the old saturation. Turn down OUT's Gain or the master volume if that's too much. DC removal moved from about 38 Hz to 5 Hz, so deep bass is no longer thinned out. Recordings use the same path.
- **CPU meter** in the title bar while playing, with a warning on dropouts; Settings lists the costliest boxes.
- **Library recipes can be inserted** on the canvas as wired patches.
- **DRIVE, CLIP, FOLD and WRAP alias far less.** They run at four times the sample rate. Measured on 1.3 and 5 kHz sines, aliasing falls from −38…+6 dB to −93…−34 dB relative to the harmonics. Each box costs about 0.35% of a core more at 48 kHz. Feedback through them is still one sample, but low frequencies arrive 3.7 samples later than before, so tight loops tune slightly lower.
- Fixed a crash in CHORUS, FLANGER and STEPS when a position rounded up to the end.
- **A straight line is a fader** while it is connected.
- **Freehand lines become sound when connected.** The cables decide what a line is, the canvas shows it, and the inspector can override it.
- **Drawn waveforms** play in tune and band-limited.
- **Drawn motions** play a line once per trigger or looped, 5 ms to 30 s long.
- **Drawn responses:** a line as a filter (no delay), a distortion curve (3.7 samples) or a spectrum (1024 samples delay).
- **Cables show the signal** passing through them; can be turned off in Settings.
- **MIDI input:** notes play KEYBOARD, knobs can be assigned to controls. New dependency: midir (MIT).
- **KICK, SNARE and HAT:** drum voices in one box each, and a Drum machine board.
- **Filter models:** LPF, HPF, BPF and NOTCH offer LADDER and GRIT beside CLEAN, which stays the default.
- **SYNTH:** a whole voice in one box; drop KEYBOARD's Pitch and Gate on it.
- **Noise and chaos:** COLOR NOISE, DUST, CRACKLE, LOGISTIC, LORENZ and GENDY, and a board with all of them.
- **WAVETABLE** morphs through drawn lines or the waves in an audio file.
- **Drawn partials:** choose "set of partials" for a freehand line and its height sets 64 partials, from left to right.
- **Physical models:** STRUCK, PLUCKED, BOWED and BLOWN, and a board with all four.
- **Frames:** draw one around boxes (F, or Cmd/Ctrl+G) to handle them as one; C closes it into a box with ports.
- **Your own modules:** save a frame by name; writing the name in any box brings in a copy.
- **Poly voices:** set a frame's Voices and a KEYBOARD or PIANO ROLL plays it as up to eight copies. MIDI and computer keys now pass all held notes.
- **Stereo cables:** two-channel files play in stereo and effects, SAMPLER and GRANULAR keep both sides. Stereo cables are drawn as double lines. Cables of older sketches stay mono until redrawn or ticked.
- **A first sketch that teaches drawing.** New users start with a lesson in seven steps; it never replaces an earlier session. Five more boards: Drawn sounds, Drawn timbres, Synth and filters, Boxes in boxes, Left and right.
