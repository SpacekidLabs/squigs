//! Distortion curves at four times the sample rate. The hard curves add first-order
//! antiderivative antialiasing: the output is the curve's average over the line
//! between two inputs. There is no block and no look-ahead, so a feedback loop through
//! a shaper still works with one sample; the filters and the average delay low
//! frequencies by `DELAY` samples.
use std::f64::consts::LN_2;

/// Delay of a shaper at low frequencies, in samples.
pub const DELAY: f32 = 3.7;

#[derive(Clone, Copy)]
pub enum Curve<'a> {
    Tanh,
    Drawn(&'a crate::response::Transfer),
    /// Hard clip at ± this level.
    Clip(f32),
    Fold,
    Wrap,
}
impl Curve<'_> {
    pub fn plain(self, x: f64) -> f64 {
        match self {
            Self::Tanh => x.tanh(),
            Self::Drawn(curve) => curve.value(x),
            Self::Clip(t) => x.clamp(-(t as f64), t as f64),
            Self::Fold => 1.0 - ((x + 1.0).rem_euclid(4.0) - 2.0).abs(),
            Self::Wrap => (x + 1.0).rem_euclid(2.0) - 1.0,
        }
    }
    fn antiderivative(self, x: f64) -> f64 {
        match self {
            // ln cosh, written so it can't overflow.
            Self::Tanh => x.abs() + (-2.0 * x.abs()).exp().ln_1p() - LN_2,
            Self::Clip(t) => {
                let (a, t) = (x.abs(), t as f64);
                if a <= t {
                    0.5 * a * a
                } else {
                    t * a - 0.5 * t * t
                }
            }
            Self::Drawn(curve) => curve.antiderivative(x),
            // Both are periodic with zero mean, so their antiderivatives are too.
            Self::Fold => {
                let u = (x + 1.0).rem_euclid(4.0);
                if u < 2.0 {
                    0.5 * u * u - u
                } else {
                    3.0 * u - 0.5 * u * u - 4.0
                }
            }
            Self::Wrap => {
                let u = (x + 1.0).rem_euclid(2.0);
                0.5 * u * u - u
            }
        }
    }
    /// The curve's average from `previous` to `x`.
    fn average(self, x: f32, previous: &mut f32) -> f32 {
        let (a, b) = (std::mem::replace(previous, x) as f64, x as f64);
        let step = b - a;
        // Beyond this, periodic curves have no phase left in an f32 anyway.
        if step.abs() < 1e-4 || a.abs().max(b.abs()) > 1e7 {
            self.plain(0.5 * (a + b)) as f32
        } else {
            ((self.antiderivative(b) - self.antiderivative(a)) / step) as f32
        }
    }
}

/// One branch of allpass sections of a polyphase half-band filter.
#[derive(Clone, Copy)]
struct Branch<const N: usize> {
    coefficients: [f32; N],
    x: [f32; N],
    y: [f32; N],
}
impl<const N: usize> Branch<N> {
    fn new(coefficients: [f32; N]) -> Self {
        Self {
            coefficients,
            x: [0.0; N],
            y: [0.0; N],
        }
    }
    #[inline]
    fn process(&mut self, mut input: f32) -> f32 {
        for i in 0..N {
            let output = self.coefficients[i] * (input - self.y[i]) + self.x[i];
            self.x[i] = input;
            self.y[i] = output;
            input = output;
        }
        input
    }
}
/// Twice the rate or half of it, with a pair of elliptic allpass branches.
#[derive(Clone, Copy)]
struct Half<const N: usize> {
    a: Branch<N>,
    b: Branch<N>,
    /// The second branch's last output while halving.
    late: f32,
}
impl<const N: usize> Half<N> {
    fn new(a: [f32; N], b: [f32; N]) -> Self {
        Self {
            a: Branch::new(a),
            b: Branch::new(b),
            late: 0.0,
        }
    }
    #[inline]
    fn up(&mut self, x: f32) -> [f32; 2] {
        [self.a.process(x), self.b.process(x)]
    }
    #[inline]
    fn down(&mut self, x: [f32; 2]) -> f32 {
        let early = self.a.process(x[0]);
        let out = 0.5 * (early + self.late);
        self.late = self.b.process(x[1]);
        out
    }
}
// 69 dB down past a transition of 1% of the doubled rate, so 20 kHz stays flat at 44.1 kHz.
fn steep() -> Half<4> {
    Half::new(
        [0.077_115_08, 0.482_070_63, 0.796_820_5, 0.941_251_4],
        [0.265_968_53, 0.665_104_15, 0.884_101_5, 0.982_005_4],
    )
}
// 53 dB over 5%; the second doubling has nothing to separate near its corner.
fn gentle() -> Half<2> {
    Half::new([0.120_732_1, 0.663_202], [0.390_362_2, 0.890_786_8])
}

#[derive(Clone)]
pub struct Shaper {
    up: (Half<4>, Half<2>),
    down: (Half<2>, Half<4>),
    previous: f32,
}
impl Default for Shaper {
    fn default() -> Self {
        Self {
            up: (steep(), gentle()),
            down: (gentle(), steep()),
            previous: 0.0,
        }
    }
}
impl Shaper {
    pub fn process(&mut self, x: f32, curve: Curve) -> f32 {
        // Keep the filters clear of values they can't recover from.
        let x = if x.is_finite() {
            x.clamp(-1e15, 1e15)
        } else {
            0.0
        };
        let mut halves = [0.0; 2];
        for (half, x) in halves.iter_mut().zip(self.up.0.up(x)) {
            let quarters = self.up.1.up(x).map(|x| match curve {
                // Smooth enough at this rate without the average.
                Curve::Tanh => x.tanh(),
                _ => curve.average(x, &mut self.previous),
            });
            *half = self.down.0.down(quarters);
        }
        self.down.1.down(halves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: f64 = 48_000.0;
    const CURVES: [(&str, Curve, f32); 4] = [
        ("DRIVE 8", Curve::Tanh, 8.0),
        ("CLIP 0.2", Curve::Clip(0.2), 1.0),
        ("FOLD 4", Curve::Fold, 4.0),
        ("WRAP 3", Curve::Wrap, 3.0),
    ];

    /// Level of everything that isn't a harmonic below half the rate, against the rest,
    /// in dB. The tone lies exactly on a bin, so there is no leakage.
    fn aliasing(mut shape: impl FnMut(f32) -> f32, drive: f32, bin: usize) -> f64 {
        const N: usize = 4096;
        let out: Vec<f64> = (0..2 * N)
            .map(|i| {
                let x = (TAU * bin as f64 * i as f64 / N as f64).sin() as f32;
                shape(x * drive) as f64
            })
            .skip(N)
            .collect();
        let (mut wanted, mut unwanted) = (0.0, 0.0);
        for k in 1..N / 2 {
            let (mut s, mut c) = (0.0, 0.0);
            for (i, y) in out.iter().enumerate() {
                let angle = TAU * (k * i % N) as f64 / N as f64;
                s += y * angle.sin();
                c += y * angle.cos();
            }
            if k % bin == 0 {
                wanted += s * s + c * c;
            } else {
                unwanted += s * s + c * c;
            }
        }
        10.0 * ((unwanted + 1e-12) / wanted).log10()
    }

    #[test]
    fn aliasing_on_high_sines_is_clearly_lower() {
        // 1.3 and 5 kHz at 48 kHz; odd bins, so folded harmonics miss the harmonics.
        for bin in [111, 427] {
            for (name, curve, drive) in CURVES {
                let mut shaper = Shaper::default();
                let before = aliasing(|x| curve.plain(x as f64) as f32, drive, bin);
                let after = aliasing(|x| shaper.process(x, curve), drive, bin);
                let hz = bin as f64 * RATE / 4096.0;
                println!("{name} at {hz:.0} Hz: {before:.1} dB before, {after:.1} dB after");
                assert!(after < before - 12.0, "{name}: {before} to {after}");
            }
        }
    }

    #[test]
    fn steady_inputs_keep_the_exact_curve_and_rough_ones_stay_bounded() {
        for (name, curve, _) in CURVES {
            for i in -20..20 {
                let x = i as f32 * 0.137;
                let mut shaper = Shaper::default();
                let mut y = 0.0;
                for _ in 0..2000 {
                    y = shaper.process(x, curve);
                }
                assert!(
                    (y as f64 - curve.plain(x as f64)).abs() < 1e-3,
                    "{name} {x}"
                );
            }
            let mut shaper = Shaper::default();
            let mut seed = 7u32;
            for i in 0..20_000 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let x = (seed as f32 / u32::MAX as f32 - 0.5) * 10f32.powi(i % 40 - 8);
                let y = shaper.process(x, curve);
                assert!(y.is_finite() && y.abs() <= 8.0, "{name} {x}: {y}");
            }
            shaper.process(f32::NAN, curve);
            shaper.process(f32::INFINITY, curve);
            let mut last = 1.0;
            for _ in 0..100_000 {
                last = shaper.process(0.0, curve);
            }
            assert!(last.abs() < 1e-3, "{name} settles: {last}");
        }
    }

    #[test]
    fn quiet_sounds_pass_flat_and_late_by_the_stated_delay() {
        for hz in [100.0, 1000.0, 10_000.0, 18_000.0] {
            let mut shaper = Shaper::default();
            let (mut s, mut c, mut reference) = (0.0, 0.0, 0.0);
            for i in 0..96_000 {
                let angle = TAU * hz * i as f64 / RATE;
                let y = shaper.process(angle.sin() as f32 * 0.01, Curve::Tanh) as f64;
                if i >= 48_000 {
                    s += y * angle.sin();
                    c += y * angle.cos();
                    reference += 0.01 * angle.sin() * angle.sin();
                }
            }
            let gain = (s * s + c * c).sqrt() / reference;
            assert!((0.97..1.03).contains(&gain), "{hz} Hz: {gain}");
            if hz <= 1000.0 {
                let delay = -c.atan2(s) / TAU * RATE / hz;
                println!("{hz} Hz: {delay:.2} samples");
                assert!((delay - DELAY as f64).abs() < 0.3, "{hz} Hz: {delay}");
            }
        }
    }
}
