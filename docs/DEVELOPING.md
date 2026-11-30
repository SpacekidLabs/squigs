# Developing Squigs

## Build and verify

```sh
cargo run --offline
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
./scripts/bundle-macos.sh --dev
open target/Squigs.app
```

The dev build is optimized for DSP, omits large debug artifacts and runs on this Mac's CPU only. For a release build, omit `--dev`:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin   # once
./scripts/bundle-macos.sh
```

This writes a universal `target/Squigs.app` (Apple Silicon + Intel, macOS 11 or later) and `dist/Squigs-<version>-universal.dmg`. The version comes from `Cargo.toml`. The app is ad-hoc signed, not notarized, so macOS asks you to allow it the first time (System Settings → Privacy & Security → Open Anyway). Native audio requires a default output device; if unavailable, the editor remains usable with a Retry audio option. Linux additionally requires ALSA and the native window/file-dialog build dependencies.

```sh
cargo run --example export_starter
cargo run --example export_reference
cargo run -- --render artifacts/sequencing.wav examples/sequencing.squigs
```

The offline renderer uses the same engine and writes four seconds of 48 kHz stereo PCM without needing an audio device. Tests cover named routing, sums, polarity, Hz/octave mapping, audio-rate modulation, gate triggering, exact feedback memory, independent cutoff/resonance modulation, all exposed parameters, canvas patching/repatching, serialization, undo, filters, and envelopes.

Modules process scalar signals. Boxes on a stereo path (`src/stereo.rs`) run once per side; `Engine::values` then holds their mean and `Engine::sides` left and right. Without any, the engine skips all of this. Graphs are prepared on the UI thread and exchanged through bounded queues; the audio callback does not allocate, lock, or perform file I/O. DRIVE, CLIP, FOLD and WRAP run at 4× the sample rate (CLIP, FOLD and WRAP with antiderivative antialiasing too); they keep one-sample feedback and delay low frequencies by 3.7 samples. CRUSH, RECTIFY and REDUCE are not oversampled. MIDI input uses midir (MIT); notes go from its thread to the KEYBOARD monitors. Polyphony, microphone capture, and plugin hosting are not implemented. The WAV recorder captures aggregate speaker output. SCOPE monitors any signal on the canvas; module and cable inspectors also display source traces. Display capture is decimated and may alias; Fast captures every sample.

## Source

`editor.rs` handles the canvas and inspectors; `model.rs` stores named attachments and shared port geometry; `parser.rs` defines module and parameter metadata; `graph.rs` schedules explicit routes and causal boundaries; `audio.rs` processes signals and publishes lock-free monitor snapshots; `sequence.rs` implements pattern parsing and clock/sequence timing; `catalog.rs` supplies the library/reference; `project.rs` validates files and stores history.

Caveat is distributed under the SIL Open Font License; see `assets/Caveat-LICENSE.txt`. Application source is MIT licensed.
