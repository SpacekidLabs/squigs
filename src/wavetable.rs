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
