# Squigs

**Draw a synthesizer.** Sketch boxes on a canvas, name them, connect them with cables, and hear the drawing. Squigs is a native macOS app, written in Rust.

![Squigs with its module menu and a small patch: an oscillator into a filter into the speakers, with an LFO moving the filter](docs/images/squigs.png)

Watch and listen: [a synth drawn from scratch in Squigs, then five boards](https://www.youtube.com/watch?v=Cp6dlGDKMks).

## Install

1. Download the latest `Squigs-…-universal.dmg` from [Releases](https://github.com/SpacekidLabs/squigs/releases). It runs on Apple Silicon and Intel Macs with macOS 11 or later.
2. Open it and drag **Squigs** into **Applications**.
3. Squigs isn't signed with an Apple developer certificate, so macOS blocks the first launch. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway** next to Squigs. On macOS 14 or earlier you can instead right-click the app and choose **Open**.

## Your first patch

The first time, Squigs opens on a short lesson: a card tells you what to draw, one thing at a time. You find it again under **Library → Examples → Draw a sound**. To start from nothing instead:

1. Press **Command-N** for an empty canvas.
2. Press **R** and drag a box. Type `OSC` and press **Enter**. This is the sound source.
3. Draw a second box next to it, type `OUT` and press **Enter**. This is the speakers.
4. Press **A** and drag from the OSC box to the OUT box to draw a cable.
5. Press **Space**. You should hear a steady tone. Press **Space** to stop.

Next, put a filter between them: draw a box named `LPF` and cable `OSC → LPF → OUT`. Click the blue **+** above it to show its controls, pick **Cutoff**, then drag that blue box sideways while the sound plays.

For finished patches, open **Library → Examples** in the sidebar. **Modules** lists everything you can draw, and **F1** opens the full reference.

## What you can do

- **Patch 84 modules.** Oscillators, filters, envelopes, effects, clocks and math. Any output can drive any input, at audio rate. See [Patching](docs/GUIDE.md#patching) and the [cheatsheet](CHEATSHEET.md).
- **Make feedback loops.** Connect anything back to itself, with one-sample delays shown on the cable. See [Feedback](docs/GUIDE.md#feedback).
- **Draw sounds.** A freehand line becomes a waveform, a motion, a filter, a distortion curve or a spectrum. See [Drawn lines as modules](docs/GUIDE.md#drawn-lines-as-modules).
- **Build your own modules.** Frame some boxes, close the frame into one box, save it by name, or play it as up to eight voices. See [Frames](docs/GUIDE.md#frames).
- **Play it.** MIDI notes and knobs, the computer keyboard, and stereo cables. See [MIDI](docs/GUIDE.md#midi).
- **Draw sequences.** Step grids, a piano roll, curves and clock dividers. See [Sequencing](docs/GUIDE.md#sequencing-on-the-canvas) and [Keyboard, piano roll and stereo](docs/GUIDE.md#keyboard-piano-roll-and-stereo).
- **Draw resonances.** Shape eight modes to turn noise or recordings into bells and imaginary materials. See [Drawable resonator bank](docs/GUIDE.md#drawable-resonator-bank).
- **Use pictures and words as signals.** Images and text can make sound, and sound can change them. See [Pictures, words and feedback](docs/GUIDE.md#pictures-words-and-feedback).
- **Play your own files.** Drop in audio for the sampler and granular modules, or browse your Mac from the Library. See [Sampler and Granular](docs/GUIDE.md#sampler-and-granular) and [Local file library](docs/GUIDE.md#local-file-library).
- **Make it talk.** Text becomes speech with a macOS voice, with no cloud service. See [Files and local speech](docs/GUIDE.md#files-and-local-speech).
- **Record.** The Record button saves the live sketch as a stereo WAV.

Squigs is experimental. It doesn't decode video or MIDI files, take microphone input, or host plugins.

## Build from source

Needs a recent stable Rust.

```sh
cargo run --release
```

To build the universal app and DMG:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin   # once
./scripts/bundle-macos.sh
```

Tests, dev builds and the source layout are in [Developing Squigs](docs/DEVELOPING.md). [IMPLEMENTATION.md](IMPLEMENTATION.md) tracks what is built compared with the product vision, and [PARAMETER_RANGES.md](PARAMETER_RANGES.md) lists the control ranges.

## License

MIT. See [LICENSE](LICENSE). The Caveat font is under the SIL Open Font License (`assets/Caveat-LICENSE.txt`).
