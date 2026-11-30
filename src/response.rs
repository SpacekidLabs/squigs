//! What a drawn line does to the sound going through it: a filter, a distortion curve
//! or a spectrum. Tables are made while preparing a graph; processing never allocates.
use crate::fft::{Complex, Fft};
use std::f32::consts::{PI, TAU};

/// Bottom of a drawn filter or spectrum; the top is 0 dB.
pub const RANGE_DB: f32 = 48.0;
const LOWEST: f32 = 20.0;
const HIGHEST: f32 = 20_000.0;
/// Length of a drawn filter's impulse response.
pub const TAPS: usize = 1024;
/// Window of a drawn spectrum, and its delay, in samples.
pub const WINDOW: usize = 1024;
const HOP: usize = WINDOW / 4;

/// Gain of a drawn curve at a frequency; its width is 20 Hz to 20 kHz, in octaves.
pub fn gain_at(curve: &[f32], hz: f32) -> f32 {
    let at = (hz.max(1.0) / LOWEST).ln() / (HIGHEST / LOWEST).ln();
    let y = crate::drawn::read(curve, at);
    10f32.powf((y - 1.0) * RANGE_DB / 20.0)
}

/// A minimum-phase filter with the drawn magnitude, so it adds no delay of its own.
pub fn filter(curve: &[f32], rate: f32) -> Vec<f32> {
    const N: usize = 8192;
    let fft = Fft::new(N);
    let mut data: Vec<_> = (0..N)
        .map(|k| {
            let hz = k.min(N - k) as f32 * rate / N as f32;
            Complex::new(gain_at(curve, hz).ln(), 0.0)
        })
        .collect();
    // The cepstrum folded onto positive time has the same magnitude at minimum phase.
    fft.inverse(&mut data);
    for x in &mut data[1..N / 2] {
        x.re *= 2.0;
    }
    for x in &mut data {
        x.im = 0.0;
    }
    for x in &mut data[N / 2 + 1..] {
        x.re = 0.0;
    }
    fft.forward(&mut data);
    for x in &mut data {
        let level = x.re.exp();
        *x = Complex::new(level * x.im.cos(), level * x.im.sin());
    }
    fft.inverse(&mut data);
    data.iter()
        .take(TAPS)
        .enumerate()
        .map(|(i, x)| {
            let fade = ((i as f32 / TAPS as f32 - 0.75).max(0.0) * 4.0 * PI).cos();
            x.re * (0.5 + 0.5 * fade)
        })
        .collect()
}
/// `history` holds `2 * TAPS` samples, each written twice so a run is never broken.
pub fn convolve(taps: &[f32], history: &mut [f32], cursor: &mut usize, input: f32) -> f32 {
    *cursor = (*cursor + TAPS - 1) % TAPS;
    history[*cursor] = input;
    history[*cursor + TAPS] = input;
    let recent = &history[*cursor..*cursor + TAPS];
    let mut sums = [0.0f32; 8];
    for (a, b) in taps.chunks_exact(8).zip(recent.chunks_exact(8)) {
        for i in 0..8 {
            sums[i] += a[i] * b[i];
        }
    }
    sums.iter().sum()
}

/// A distortion curve from inputs −1…1 to outputs −1…1, flat outside, with the
/// integral its antialiasing needs.
pub struct Transfer {
    values: Vec<f32>,
    integral: Vec<f64>,
}
impl Transfer {
    /// `curve` is 0…1 at both ends of each axis.
    pub fn new(curve: &[f32]) -> Self {
        let values: Vec<f32> = curve.iter().map(|y| y * 2.0 - 1.0).collect();
        let cell = 2.0 / (values.len() - 1) as f64;
        let mut integral = vec![0.0];
        for pair in values.windows(2) {
            let last = integral[integral.len() - 1];
            integral.push(last + 0.5 * (pair[0] + pair[1]) as f64 * cell);
        }
        Self { values, integral }
    }
    pub fn value(&self, x: f64) -> f64 {
        crate::drawn::read(&self.values, (x * 0.5 + 0.5) as f32) as f64
    }
    pub fn antiderivative(&self, x: f64) -> f64 {
        let last = self.values.len() - 1;
        if x <= -1.0 {
            return (x + 1.0) * self.values[0] as f64;
        }
        if x >= 1.0 {
            return self.integral[last] + (x - 1.0) * self.values[last] as f64;
        }
        let at = (x + 1.0) * 0.5 * last as f64;
        let i = (at as usize).min(last - 1);
        let t = at - i as f64;
        let (a, b) = (self.values[i] as f64, self.values[i + 1] as f64);
        self.integral[i] + (a * t + 0.5 * (b - a) * t * t) * 2.0 / last as f64
    }
}

/// Gain of every bin of a drawn spectrum.
pub fn spectrum(curve: &[f32], rate: f32) -> Vec<f32> {
    (0..=WINDOW / 2)
        .map(|k| gain_at(curve, k as f32 * rate / WINDOW as f32))
        .collect()
}

/// Gives the sound the drawn spectrum: each moment's own balance is flattened, the
/// drawn one is put in its place, and the level is kept.
pub struct Spectral {
    fft: Fft,
    window: Vec<f32>,
    input: Vec<f32>,
    output: Vec<f32>,
    cursor: usize,
    data: Vec<Complex>,
    /// Running sum of magnitudes, for the smoothing.
    sums: Vec<f32>,
}
impl Default for Spectral {
    fn default() -> Self {
        Self {
            fft: Fft::new(WINDOW),
            window: (0..WINDOW)
                .map(|i| 0.5 - 0.5 * (TAU * i as f32 / WINDOW as f32).cos())
                .collect(),
            input: vec![0.0; WINDOW],
            output: vec![0.0; WINDOW],
            cursor: 0,
            data: vec![Complex::default(); WINDOW],
            sums: vec![0.0; WINDOW / 2 + 2],
        }
    }
}
impl Spectral {
    pub fn reset(&mut self) {
        self.input.fill(0.0);
        self.output.fill(0.0);
        self.cursor = 0;
    }
    pub fn process(&mut self, input: f32, gains: &[f32]) -> f32 {
        self.input[self.cursor] = if input.is_finite() { input } else { 0.0 };
        let out = std::mem::take(&mut self.output[self.cursor]);
        self.cursor = (self.cursor + 1) % WINDOW;
        if self.cursor.is_multiple_of(HOP) {
            self.frame(gains);
        }
        out
    }
    fn frame(&mut self, gains: &[f32]) {
        for i in 0..WINDOW {
            let x = self.input[(self.cursor + i) % WINDOW] * self.window[i];
            self.data[i] = Complex::new(x, 0.0);
        }
        self.fft.forward(&mut self.data);
        let half = WINDOW / 2;
        for k in 0..=half {
            self.sums[k + 1] = self.sums[k] + self.data[k].magnitude();
        }
        let (mut before, mut after) = (0.0f32, 0.0f32);
        for (k, gain) in gains.iter().enumerate().take(half + 1) {
            let reach = 3 + k / 8;
            let (low, high) = (k.saturating_sub(reach), (k + reach + 1).min(half + 1));
            let average = (self.sums[high] - self.sums[low]) / (high - low) as f32;
            let x = self.data[k];
            let scale = gain / (average + 1e-9);
            let y = Complex::new(x.re * scale, x.im * scale);
            before += x.re * x.re + x.im * x.im;
            after += y.re * y.re + y.im * y.im;
            self.data[k] = y;
        }
        let level = if before < 1e-12 || !after.is_finite() {
            0.0
        } else {
            (before / after.max(1e-20)).sqrt()
        };
        for k in 0..=half {
            let x = self.data[k];
            let y = Complex::new(x.re * level, x.im * level);
            self.data[k] = y;
            if k > 0 && k < half {
                self.data[WINDOW - k] = Complex::new(y.re, -y.im);
            }
        }
        self.fft.inverse(&mut self.data);
        // Four overlapping squared windows add up to 1.5.
        for i in 0..WINDOW {
            self.output[(self.cursor + i) % WINDOW] += self.data[i].re * self.window[i] / 1.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve with a bump: −24 dB at the bottom, 0 dB at 1 kHz, −36 dB at the top.
    fn bump() -> Vec<f32> {
        (0..512)
            .map(|i| {
                let x = i as f32 / 511.0;
                let middle = (1000.0f32 / 20.0).ln() / 1000.0f32.ln();
                if x < middle {
                    0.5 + 0.5 * x / middle
                } else {
                    1.0 - 0.75 * (x - middle) / (1.0 - middle)
                }
            })
            .collect()
    }

    #[test]
    fn a_drawn_filter_has_the_drawn_gain_and_starts_at_once() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let curve = bump();
            let taps = filter(&curve, rate);
            for hz in [150.0, 300.0, 700.0, 1000.0, 2500.0, 6000.0, 12_000.0] {
                let mut history = vec![0.0; 2 * TAPS];
                let mut cursor = 0;
                let (mut s, mut c) = (0.0f32, 0.0f32);
                for i in 0..20_000 {
                    let angle = (i as f32 * hz / rate).fract() * TAU;
                    let y = convolve(&taps, &mut history, &mut cursor, angle.sin());
                    if i >= 4000 {
                        s += y * angle.sin();
                        c += y * angle.cos();
                    }
                }
                let gain = (s * s + c * c).sqrt() / 8000.0;
                let error = 20.0 * (gain / gain_at(&curve, hz)).log10();
                assert!(error.abs() < 1.5, "{hz} Hz at {rate}: {error} dB");
            }
            // Minimum phase: most of the response is in the first milliseconds.
            let energy = |t: &[f32]| t.iter().map(|x| x * x).sum::<f32>();
            assert!(energy(&taps[..rate as usize / 1000]) > 0.8 * energy(&taps));
        }
    }

    #[test]
    fn a_drawn_distortion_follows_the_curve_without_audible_aliasing() {
        use crate::shaper::{Curve, Shaper};
        let curve: Vec<f32> = (0..1025)
            .map(|i| {
                let x = i as f32 / 512.0 - 1.0;
                0.5 + 0.5 * (4.0 * x).tanh() / 4f32.tanh() * (1.0 - 0.3 * x * x)
            })
            .collect();
        let transfer = Transfer::new(&curve);
        for x in [-1.5f64, -1.0, -0.4, 0.0, 0.25, 0.9, 2.0] {
            let mut shaper = Shaper::default();
            let mut y = 0.0;
            for _ in 0..2000 {
                y = shaper.process(x as f32, Curve::Drawn(&transfer));
            }
            assert!((y as f64 - transfer.value(x)).abs() < 2e-3, "{x}");
            let slope =
                (transfer.antiderivative(x + 1e-4) - transfer.antiderivative(x - 1e-4)) / 2e-4;
            assert!((slope - transfer.value(x)).abs() < 1e-3, "{x}");
        }
        for bin in [111usize, 427] {
            let mut shaper = Shaper::default();
            let out: Vec<f32> = (0..8192)
                .map(|i| {
                    let x = (TAU * (bin * i % 4096) as f32 / 4096.0).sin();
                    shaper.process(x, Curve::Drawn(&transfer))
                })
                .skip(4096)
                .collect();
            let level = crate::wavetable::tests::unwanted(&out, bin);
            assert!(level < -60.0, "bin {bin}: {level} dB");
        }
    }

    #[test]
    fn a_drawn_spectrum_replaces_the_balance_and_keeps_the_level() {
        let curve = bump();
        let gains = spectrum(&curve, 48_000.0);
        let mut seed = 1u32;
        let mut noise = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        // Dark noise in: its own slope must not survive.
        let (mut low, mut spectral) = (0.0, Spectral::default());
        let (mut power_in, mut power_out) = (0.0f32, 0.0f32);
        let fft = Fft::new(1024);
        let mut bins = [0.0f32; 513];
        let mut block = vec![Complex::default(); 1024];
        for i in 0..1024 * 120 {
            low += 0.1 * (noise() - low);
            let y = spectral.process(low, &gains);
            if i >= 2048 {
                power_in += low * low;
                power_out += y * y;
                let window = 0.5 - 0.5 * (TAU * (i % 1024) as f32 / 1024.0).cos();
                block[i % 1024] = Complex::new(y * window, 0.0);
                if i % 1024 == 1023 {
                    fft.forward(&mut block);
                    for (bin, x) in bins.iter_mut().zip(&block) {
                        *bin += x.re * x.re + x.im * x.im;
                    }
                }
            }
        }
        let level = 10.0 * (power_out / power_in).log10();
        assert!(level.abs() < 2.0, "{level} dB");
        let band = |hz: f32| {
            let k = (hz / 48_000.0 * 1024.0) as usize;
            bins[k - 2..=k + 2].iter().sum::<f32>()
        };
        for hz in [300.0, 500.0, 2500.0, 5000.0, 10_000.0] {
            let measured = 10.0 * (band(hz) / band(1000.0)).log10();
            let drawn = 20.0 * (gain_at(&curve, hz) / gain_at(&curve, 1000.0)).log10();
            assert!(
                (measured - drawn).abs() < 3.0,
                "{hz}: {measured} for {drawn}"
            );
        }
    }

    #[test]
    fn a_drawn_spectrum_delays_by_its_window_and_silence_stays_silent() {
        let gains = spectrum(&vec![1.0; 64], 48_000.0);
        let mut spectral = Spectral::default();
        let (mut moment, mut total) = (0.0f64, 0.0f64);
        for i in 0..8192 {
            let y = spectral.process(if i == 2000 { 1.0 } else { 0.0 }, &gains) as f64;
            moment += i as f64 * y * y;
            total += y * y;
        }
        let delay = moment / total - 2000.0;
        assert!((delay - WINDOW as f64).abs() < 4.0, "{delay}");
        for _ in 0..4096 {
            assert_eq!(spectral.process(0.0, &gains), 0.0);
        }
    }
}
