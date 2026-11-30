//! Band-limited single cycles. A cycle is stored once per octave, each copy with half
//! the harmonics of the one before, and read with cubic interpolation, so a note never
//! contains a harmonic above half the sample rate.
use crate::fft::{Complex, Fft};

pub const SIZE: usize = 2048;
/// The fullest copy; the cycle is oversampled four times even there.
const HARMONICS: usize = 512;
const LEVELS: usize = 10;

pub struct Cycle {
    /// Each with one point before and two after the cycle, for the interpolation.
    levels: Vec<Vec<f32>>,
}
impl Cycle {
    /// From one cycle of `SIZE` points; its mean is removed and its peak set to 1.
    pub fn new(points: &[f32]) -> Self {
        let mut spectrum: Vec<_> = points.iter().map(|x| Complex::new(*x, 0.0)).collect();
        spectrum.resize(SIZE, Complex::default());
        Fft::new(SIZE).forward(&mut spectrum);
        Self::from_spectrum(&spectrum[..=HARMONICS])
    }
    /// From the first `HARMONICS` bins of a cycle's spectrum.
    fn from_spectrum(bins: &[Complex]) -> Self {
        let fft = Fft::new(SIZE);
        let mut scale = 0.0;
        let levels = (0..LEVELS)
            .map(|level| {
                let harmonics = HARMONICS >> level;
                let mut data = vec![Complex::default(); SIZE];
                for k in 1..=harmonics.min(bins.len() - 1) {
                    // A gentle roll-off of the last quarter keeps edges from ringing.
                    let edge = (k as f32 / harmonics as f32 - 0.75).max(0.0) * 4.0;
                    let keep = if harmonics < 8 {
                        1.0
                    } else {
                        0.5 + 0.5 * (edge * std::f32::consts::PI * 0.9).cos()
                    };
                    let bin = Complex::new(bins[k].re * keep, bins[k].im * keep);
                    data[k] = bin;
                    data[SIZE - k] = Complex::new(bin.re, -bin.im);
                }
                fft.inverse(&mut data);
                if level == 0 {
                    let peak = data.iter().map(|x| x.re.abs()).fold(0.0, f32::max);
                    scale = if peak > 1e-6 { 1.0 / peak } else { 0.0 };
                }
                let mut points = Vec::with_capacity(SIZE + 3);
                points.push(data[SIZE - 1].re * scale);
                points.extend(data.iter().map(|x| x.re * scale));
                points.push(data[0].re * scale);
                points.push(data[1].re * scale);
                points
            })
            .collect();
        Self { levels }
    }
    /// `phase` 0…1; `step` is the phase moved per sample.
    pub fn read(&self, phase: f32, step: f32) -> f32 {
        // Level n is safe while HARMONICS >> n harmonics stay below 0.48 of the rate.
        let octave = (step.abs().max(1e-9) * HARMONICS as f32 / 0.48).log2();
        let last = (LEVELS - 1) as f32;
        // Between two safe levels, fade, so a glide has no jumps in brightness.
        let position = (octave + 1.0).clamp(0.0, last);
        let level = position as usize;
        let upper = (level + 1).min(LEVELS - 1);
        let fade = position - level as f32;
        let at = phase.rem_euclid(1.0) * SIZE as f32;
        let i = (at as usize).min(SIZE - 1);
        let t = at - i as f32;
        let low = cubic(&self.levels[level], i, t);
        if fade <= 0.0 || upper == level {
            low
        } else {
            low + (cubic(&self.levels[upper], i, t) - low) * fade
        }
    }
}

fn cubic(points: &[f32], i: usize, t: f32) -> f32 {
    let [a, b, c, d] = [points[i], points[i + 1], points[i + 2], points[i + 3]];
    let e = 0.5 * (c - a);
    let f = a - 2.5 * b + 2.0 * c - 0.5 * d;
    let g = 0.5 * (d - a) + 1.5 * (b - c);
    ((g * t + f) * t + e) * t + b
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Level of everything but the harmonics of `bin`, relative to them, in dB.
    pub(crate) fn unwanted(out: &[f32], bin: usize) -> f32 {
        let n = out.len();
        let mut data: Vec<_> = out.iter().map(|x| Complex::new(*x, 0.0)).collect();
        Fft::new(n).forward(&mut data);
        let (mut good, mut bad) = (0.0f64, 1e-12f64);
        for (k, x) in data.iter().enumerate().take(n / 2).skip(1) {
            let power = (x.magnitude() as f64).powi(2);
            if k % bin == 0 {
                good += power;
            } else {
                bad += power;
            }
        }
        (10.0 * (bad / good).log10()) as f32
    }
    fn saw() -> Vec<f32> {
        (0..SIZE).map(|i| i as f32 / SIZE as f32).collect()
    }

    #[test]
    fn low_notes_keep_their_shape() {
        let wave: Vec<f32> = (0..SIZE)
            .map(|i| {
                let x = i as f32 / SIZE as f32 * std::f32::consts::TAU;
                x.sin() + 0.4 * (3.0 * x).sin() + 0.1 * (7.0 * x).cos()
            })
            .collect();
        let peak = wave.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let cycle = Cycle::new(&wave);
        for (i, x) in wave.iter().enumerate() {
            let y = cycle.read(i as f32 / SIZE as f32, 55.0 / 48_000.0);
            assert!((y - x / peak).abs() < 0.01, "{i}");
        }
    }

    #[test]
    fn high_notes_do_not_alias() {
        let cycle = Cycle::new(&saw());
        for bin in [37usize, 111, 427, 1001, 2003, 5003] {
            let step = bin as f32 / 16_384.0;
            let out: Vec<f32> = (0..16_384)
                .map(|i| cycle.read((bin * i % 16_384) as f32 / 16_384.0, step))
                .collect();
            let level = unwanted(&out, bin);
            assert!(level < -60.0, "{} Hz: {level} dB", step * 48_000.0);
        }
        // Nothing but silence is left at and above half the rate's reach.
        assert!(cycle.read(0.3, 0.49).abs() <= 1.2);
    }

    #[test]
    fn flat_and_empty_cycles_are_silent() {
        for points in [vec![0.7; SIZE], vec![]] {
            let cycle = Cycle::new(&points);
            assert!((0..100).all(|i| cycle.read(i as f32 * 0.01, 0.01) == 0.0));
        }
    }
}

#[cfg(test)]
mod module_tests {
    use super::tests::unwanted;
    use crate::{audio::Engine, graph::Graph, lines, media, model::*, parser::*};

    fn line(p: &mut Project, left: f32, shape: fn(f32) -> f32) -> Id {
        let points = (0..=200)
            .map(|i| {
                let t = i as f32 / 200.0;
                [left + t * 100.0, -50.0 * shape(t)]
            })
            .collect();
        p.add(Drawing::Freehand { points }, INK)
    }
    fn sine(t: f32) -> f32 {
        (t * std::f32::consts::TAU).sin()
    }
    fn third(t: f32) -> f32 {
        (t * std::f32::consts::TAU * 3.0).sin()
    }
    fn play(p: &Project, id: Id, samples: usize) -> Vec<f32> {
        let graph = Graph::from_project(p);
        assert!(graph.warnings.is_empty(), "{:?}", graph.warnings);
        let mut e = Engine::new(&graph, 48_000.0);
        (0..samples)
            .map(|_| {
                e.sample_stereo(true, false);
                e.value(id).unwrap()
            })
            .collect()
    }
    fn turns(x: &[f32]) -> usize {
        x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
    }
    fn file(samples: &[f32]) -> media::Asset {
        let mut data = std::io::Cursor::new(vec![]);
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut w = hound::WavWriter::new(&mut data, spec).unwrap();
        samples.iter().for_each(|x| w.write_sample(*x).unwrap());
        w.finalize().unwrap();
        media::Asset::from_bytes("w.wav".into(), String::new(), data.into_inner()).unwrap()
    }

    #[test]
    fn drawn_waves_are_ordered_from_left_to_right_and_saved() {
        let mut p = Project::empty();
        // The right one is drawn and connected first.
        let right = line(&mut p, 500.0, third);
        let left = line(&mut p, 0.0, sine);
        let table = lines::tests::boxed(&mut p, "WAVETABLE\n100 Hz\nGAIN 1");
        lines::tests::cable(&mut p, right, table, None);
        lines::tests::cable(&mut p, left, table, None);
        let loaded = crate::project::decode(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(loaded, p);
        let at = |position: f32| {
            let mut p = loaded.clone();
            let text = p.element_mut(table).unwrap().text_mut().unwrap();
            Param::Position.write(text, position);
            turns(&play(&p, table, 48_000)[2400..])
        };
        assert!((94..=96).contains(&at(0.0)));
        assert!((284..=286).contains(&at(1.0)));
    }

    #[test]
    fn loaded_waves_play_frame_by_frame_or_as_one_cycle() {
        let mut p = Project::empty();
        let table = lines::tests::boxed(&mut p, "WAVETABLE\n100 Hz\nGAIN 1\nPOSITION 1");
        let frames: Vec<f32> = [sine as fn(f32) -> f32, third]
            .iter()
            .flat_map(|f| (0..2048).map(move |i| 0.5 * f(i as f32 / 2048.0)))
            .collect();
        p.element_mut(table).unwrap().asset = Some(file(&frames));
        assert!((284..=286).contains(&turns(&play(&p, table, 48_000)[2400..])));
        let short: Vec<f32> = (0..600).map(|i| third(i as f32 / 600.0)).collect();
        p.element_mut(table).unwrap().asset = Some(file(&short));
        let out = play(&p, table, 48_000);
        assert!((284..=286).contains(&turns(&out[2400..])));
        assert!(out.iter().all(|x| x.abs() < 1.02));
        // Anything else: pieces of it, without seams.
        let long: Vec<f32> = (0..300_001).map(|i| (i as f32 * 0.01).sin()).collect();
        p.element_mut(table).unwrap().asset = Some(file(&long));
        let out = play(&p, table, 9600);
        assert!(out.windows(2).all(|w| (w[1] - w[0]).abs() < 0.3));
    }

    #[test]
    fn other_cables_dropped_on_it_find_their_parameter() {
        for (source, param) in [("KEYBOARD", Param::Frequency), ("LFO", Param::Position)] {
            let mut p = Project::empty();
            let a = lines::tests::boxed(&mut p, source);
            let b = lines::tests::boxed(&mut p, "WAVETABLE");
            let wire = lines::tests::cable(&mut p, a, b, None);
            let Drawing::Arrow { to, .. } = &p.element(wire).unwrap().drawing else {
                panic!()
            };
            assert_eq!(to.parameter, Some(param));
            assert!(Graph::from_project(&p).warnings.is_empty());
        }
    }

    #[test]
    fn position_moves_at_audio_rate_without_clicks() {
        for source in [
            "SQUARE\n150 Hz\nAMP 0.5",
            "NOISE\nAMP 0.5",
            "SQUARE\n3000 Hz\nAMP 0.5",
        ] {
            let p = crate::recipes::assemble(
                &[
                    (source, 0.0, 0.0),
                    ("WAVETABLE\n100 Hz\nGAIN 1\nPOSITION 0.5", 1.0, 0.0),
                ],
                &[crate::recipes::control(0, 1, Param::Position, 1.0)],
            );
            // Three waves apart in one step is spread over half a millisecond; the
            // square's own edges are the steepest thing left.
            let still = {
                let mut q = p.clone();
                q.elements
                    .retain(|e| !matches!(e.drawing, Drawing::Arrow { .. }));
                let text = q.element_mut(2).unwrap().text_mut().unwrap();
                Param::Position.write(text, 1.0);
                step(&play(&q, 2, 48_000))
            };
            let moving = step(&play(&p, 2, 48_000));
            assert!(moving < still * 1.05, "{source}: {moving} for {still}");
        }
        // With smooth waves nothing steep is left at all.
        let mut p = Project::empty();
        let a = line(&mut p, 0.0, sine);
        let b = line(&mut p, 200.0, |t| sine(t + 0.5));
        let table = lines::tests::boxed(&mut p, "WAVETABLE\n100 Hz\nGAIN 1\nPOSITION 0.5");
        let square = lines::tests::boxed(&mut p, "SQUARE\n133 Hz\nAMP 0.5");
        for line in [a, b] {
            lines::tests::cable(&mut p, line, table, None);
        }
        let wire = lines::tests::cable(&mut p, square, table, Some(Param::Position));
        p.element_mut(wire).unwrap().amount = 1.0;
        let found = step(&play(&p, table, 48_000));
        assert!(found < 0.1, "{found}");
    }
    fn step(x: &[f32]) -> f32 {
        x.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn high_notes_between_waves_do_not_alias() {
        for bin in [1001usize, 2503, 5003] {
            let hz = bin as f32 * 48_000.0 / 16_384.0;
            let text = format!("WAVETABLE\n{hz} Hz\nGAIN 1\nPOSITION 0.83");
            let p = crate::recipes::assemble(&[(&text, 0.0, 0.0)], &[]);
            let out = play(&p, 1, 16_384 + 4800);
            let level = unwanted(&out[4800..], bin);
            assert!(level < -50.0, "{hz} Hz: {level} dB");
        }
    }

    #[test]
    fn changing_the_waves_does_not_click() {
        let mut p = Project::empty();
        let a = line(&mut p, 0.0, sine);
        let table = lines::tests::boxed(&mut p, "WAVETABLE\n100 Hz\nGAIN 1");
        lines::tests::cable(&mut p, a, table, None);
        let mut engine = Engine::new(&Graph::from_project(&p), 48_000.0);
        let mut last = 0.0f32;
        let shapes: [fn(f32) -> f32; 3] = [third, |t| sine(t + 0.3), sine];
        for shape in shapes {
            for i in 0..4931 {
                engine.sample_stereo(true, false);
                let x = engine.value(table).unwrap();
                assert!(i == 0 && last == 0.0 || (x - last).abs() < 0.07);
                last = x;
            }
            let points = (0..=200)
                .map(|i| [i as f32 * 0.5, -50.0 * shape(i as f32 / 200.0)])
                .collect();
            p.element_mut(a).unwrap().drawing = Drawing::Freehand { points };
            let mut next = Engine::new(&Graph::from_project(&p), 48_000.0);
            next.inherit(&mut engine);
            engine = next;
        }
    }
}
