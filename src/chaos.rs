//! Coloured noise, random impulses, chaotic maps and stochastic waves. Nothing here can
//! run away: maps are bounded, and one that settles on zero is pushed off it.
use crate::{
    parser::{Module, Output},
    units::Noise,
};
use std::f32::consts::TAU;

/// New values at the module's Frequency: how many are due at this sample.
#[derive(Default)]
struct Rate {
    phase: f32,
    started: bool,
}
impl Rate {
    fn due(&mut self, hz: f32, rate: f32) -> bool {
        if !self.started {
            self.started = true;
            return true;
        }
        self.phase += (hz.max(0.0) / rate).min(1.0);
        let due = self.phase >= 1.0;
        if due {
            self.phase -= 1.0;
        }
        due
    }
}

pub struct ColorNoise {
    noise: Noise,
    clock: Rate,
    held: f32,
    pink: [f32; 6],
    brown: f32,
}
impl ColorNoise {
    pub fn new(seed: u32) -> Self {
        Self {
            noise: Noise::new(seed),
            clock: Rate::default(),
            held: 0.0,
            pink: [0.0; 6],
            brown: 0.0,
        }
    }
    pub fn process(&mut self, m: &Module, rate: f32) -> f32 {
        if self.clock.due(m.frequency, rate) {
            self.held = self.noise.sample();
        }
        let white = self.held;
        // Corners in hertz, so every sample rate sounds the same.
        let mut pink = 0.0;
        for (i, state) in self.pink.iter_mut().enumerate() {
            let hz = [10.0, 45.0, 200.0, 900.0, 4000.0, 18_000.0][i];
            *state += (1.0 - (-TAU * hz / rate).exp()) * (white - *state);
            pink += *state * [1.0, 0.471, 0.224, 0.105, 0.05, 0.0236][i];
        }
        self.brown += (1.0 - (-TAU * 25.0 / rate).exp()) * (white - self.brown);
        let tilt = m.brightness.clamp(-1.0, 1.0);
        // All three are about as loud as NOISE at 48 kHz.
        let level = (rate / 48_000.0).sqrt();
        let x = white * tilt.max(0.0)
            + pink * level * 9.1 * (1.0 - tilt.abs())
            + self.brown * level * 16.0 * (-tilt).max(0.0);
        x.clamp(-4.0, 4.0) * m.amplitude
    }
}

pub struct Dust {
    noise: Noise,
    trigger: f32,
}
impl Dust {
    pub fn new(seed: u32) -> Self {
        Self {
            noise: Noise::new(seed),
            trigger: 0.0,
        }
    }
    pub fn process(&mut self, m: &Module, rate: f32, ports: &mut [f32]) -> f32 {
        let chance = m.density.clamp(0.0, rate) / rate;
        let falls = (self.noise.sample() + 1.0) * 0.5 < chance;
        self.trigger = if falls {
            0.001
        } else {
            (self.trigger - 1.0 / rate).max(0.0)
        };
        ports[Output::Trigger as usize] = (self.trigger > 0.0) as u8 as f32;
        if falls {
            (0.6 + 0.4 * self.noise.sample()) * m.amplitude
        } else {
            0.0
        }
    }
}

#[derive(Default)]
pub struct Crackle {
    clock: Rate,
    y: [f32; 2],
    still: u32,
}
impl Crackle {
    pub fn process(&mut self, m: &Module, rate: f32) -> f32 {
        if self.clock.due(m.frequency, rate) {
            let p = 1.0 + m.depth.clamp(0.0, 1.0) * 0.95;
            let y = (p * self.y[0] - self.y[1] - 0.05).abs();
            self.still = if (y - self.y[0]).abs() < 1.0e-4 {
                self.still + 1
            } else {
                0
            };
            self.y = [y, self.y[0]];
            if !y.is_finite() || y > 2.0 || self.still > 16 {
                self.y = [0.3, 0.35];
                self.still = 0;
            }
        }
        (self.y[0] * 2.0 - 0.3).clamp(-1.0, 4.0) * m.amplitude
    }
}

pub struct Logistic {
    clock: Rate,
    x: f32,
}
impl Default for Logistic {
    fn default() -> Self {
        Self {
            clock: Rate::default(),
            x: 0.37,
        }
    }
}
impl Logistic {
    pub fn process(&mut self, m: &Module, rate: f32) -> f32 {
        if self.clock.due(m.frequency, rate) {
            let r = 2.9 + 1.1 * m.depth.clamp(0.0, 1.0);
            self.x = r * self.x * (1.0 - self.x);
            // 0 and 1 (which leads to 0) are for ever.
            if !(1.0e-5..=1.0 - 1.0e-5).contains(&self.x) {
                self.x = 0.37;
            }
        }
        (self.x * 2.0 - 1.0) * m.amplitude
    }
}

const ORBIT: f32 = 0.75;
const START: [f32; 3] = [1.0, 1.0, 24.0];
pub struct Lorenz(pub [f32; 3]);
impl Default for Lorenz {
    fn default() -> Self {
        Self(START)
    }
}
impl Lorenz {
    /// One Runge–Kutta step.
    fn step(&mut self, h: f32, rho: f32) {
        let slope =
            |[x, y, z]: [f32; 3]| [10.0 * (y - x), x * (rho - z) - y, x * y - 8.0 / 3.0 * z];
        let along = |a: [f32; 3], s: [f32; 3], h: f32| std::array::from_fn(|i| a[i] + s[i] * h);
        let a = slope(self.0);
        let b = slope(along(self.0, a, h * 0.5));
        let c = slope(along(self.0, b, h * 0.5));
        let d = slope(along(self.0, c, h));
        for (i, value) in self.0.iter_mut().enumerate() {
            *value += h / 6.0 * (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]);
        }
    }
    pub fn process(&mut self, m: &Module, rate: f32, ports: &mut [f32]) -> f32 {
        // Frequency is about how often it goes round; four steps are as fast as it gets.
        let h = (m.frequency.max(0.0) * ORBIT / rate).min(0.06);
        let rho = 24.5 + 23.5 * m.depth.clamp(0.0, 1.0);
        let steps = (h / 0.015).ceil().clamp(1.0, 4.0);
        for _ in 0..steps as usize {
            self.step(h / steps, rho);
        }
        let [x, y, z] = self.0;
        let outside = self.0.iter().any(|v| !v.is_finite() || v.abs() > 200.0);
        // With x and y at zero it would sink to the origin and stay.
        if outside || x.abs() + y.abs() < 1.0e-3 {
            self.0 = START;
        }
        let [x, y, z] = if outside { START } else { [x, y, z] };
        ports[Output::Left as usize] = y / 32.0 * m.amplitude;
        ports[Output::Right as usize] = (z - rho + 4.5) / 25.0 * m.amplitude;
        x / 24.0 * m.amplitude
    }
}

const POINTS: usize = 12;
/// After Xenakis: straight lines between points whose heights and distances each take a
/// random step every time the wave comes round, turning back at the limits.
pub struct Gendy {
    noise: Noise,
    heights: [f32; POINTS],
    lengths: [f32; POINTS],
    at: usize,
    phase: f32,
    from: f32,
}
impl Gendy {
    pub fn new(seed: u32) -> Self {
        let mut noise = Noise::new(seed);
        Self {
            heights: std::array::from_fn(|_| noise.sample() * 0.8),
            lengths: [1.0; POINTS],
            noise,
            at: 0,
            phase: 0.0,
            from: 0.0,
        }
    }
    pub fn process(&mut self, m: &Module, rate: f32) -> f32 {
        let hz = m.frequency.clamp(0.0, rate * 0.25 / POINTS as f32 * 2.0);
        self.phase += hz * POINTS as f32 / (rate * self.lengths[self.at]);
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.from = self.heights[self.at];
            let i = self.at;
            self.heights[i] = mirror(
                self.heights[i] + self.noise.sample() * m.depth.clamp(0.0, 1.0),
                -1.0,
                1.0,
            );
            self.lengths[i] = mirror(
                self.lengths[i] + self.noise.sample() * 0.5 * m.spread.clamp(0.0, 1.0),
                0.4,
                1.8,
            );
            // Back to even distances when Spread is taken away.
            self.lengths[i] += (1.0 - self.lengths[i]) * (1.0 - m.spread.clamp(0.0, 1.0)) * 0.1;
            self.at = (i + 1) % POINTS;
        }
        let to = self.heights[self.at];
        (self.from + (to - self.from) * self.phase) * m.amplitude
    }
}
fn mirror(x: f32, low: f32, high: f32) -> f32 {
    let x = if x > high { 2.0 * high - x } else { x };
    let x = if x < low { 2.0 * low - x } else { x };
    x.clamp(low, high)
}

#[cfg(test)]
mod tests {
    use crate::{
        fft::{Complex, Fft},
        parser,
        parser::{Output, OUTPUTS},
        units::Unit,
    };

    fn run(label: &str, samples: usize, rate: f32) -> (Vec<f32>, Vec<[f32; OUTPUTS]>) {
        let m = parser::parse(label).unwrap();
        let mut unit = Unit::new(m.kind, rate, 5).unwrap();
        (0..samples)
            .map(|_| {
                let mut ports = [0.0; OUTPUTS];
                (unit.process(0.0, &m, rate, &mut ports), ports)
            })
            .unzip()
    }
    /// Power between two frequencies, per hertz, in decibels.
    fn band(x: &[f32], low: f32, high: f32, rate: f32) -> f32 {
        const N: usize = 4096;
        let fft = Fft::new(N);
        let (mut sum, mut bins) = (0.0, 0);
        for part in x.chunks_exact(N) {
            let mut data: Vec<_> = part
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos();
                    Complex::new(x * w, 0.0)
                })
                .collect();
            fft.forward(&mut data);
            for (k, bin) in data[1..N / 2].iter().enumerate() {
                let hz = (k + 1) as f32 * rate / N as f32;
                if (low..high).contains(&hz) {
                    sum += bin.magnitude().powi(2);
                    bins += 1;
                }
            }
        }
        10.0 * (sum / bins as f32).log10()
    }

    #[test]
    fn colours_fall_by_their_slope() {
        for rate in [44_100.0, 96_000.0] {
            for (tilt, slope) in [(1.0, 0.0), (0.0, -3.0), (-1.0, -6.0)] {
                let label = format!("COLOR NOISE\nGAIN 1\nBRIGHTNESS {tilt}");
                let mut m = parser::parse(&label).unwrap();
                m.frequency = rate;
                let mut unit = Unit::new(m.kind, rate, 5).unwrap();
                let x: Vec<f32> = (0..1 << 19)
                    .map(|_| unit.process(0.0, &m, rate, &mut [0.0; OUTPUTS]))
                    .collect();
                // Six octaves apart.
                let found = (band(&x, 9000.0, 12_000.0, rate) - band(&x, 140.0, 190.0, rate)) / 6.0;
                assert!(
                    (found - slope).abs() < 0.8,
                    "{tilt} at {rate}: {found} dB/oct"
                );
                let rms = (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt();
                assert!((0.3..0.9).contains(&rms), "{tilt} at {rate}: rms {rms}");
            }
        }
    }

    #[test]
    fn dust_falls_at_its_density() {
        for density in [0.0, 3.0, 200.0, 4000.0] {
            let seconds = 20.0;
            let (x, ports) = run(&format!("DUST\nDENSITY {density}"), 960_000, 48_000.0);
            let found = x.iter().filter(|x| **x > 0.0).count() as f32 / seconds;
            let tolerance = 4.0 * (density / seconds).sqrt();
            assert!((found - density).abs() <= tolerance, "{density}: {found}");
            let high = ports
                .iter()
                .filter(|p| p[Output::Trigger as usize] > 0.5)
                .count();
            assert_eq!(high > 0, density > 0.0);
        }
    }

    #[test]
    fn chaotic_maps_neither_run_away_nor_get_stuck() {
        for label in ["CRACKLE", "LOGISTIC", "LORENZ", "GENDY"] {
            for depth in [0.0, 0.3, 0.6, 0.83, 0.95, 1.0] {
                for hz in [3.0, 400.0, 20_000.0] {
                    let mut text = format!("{label}\nFREQ {hz}\nDEPTH {depth}\nSPREAD 1");
                    if label == "GENDY" && depth == 0.0 {
                        text.push_str("\nSPREAD 0");
                    }
                    let (x, ports) = run(&text, 480_000, 48_000.0);
                    assert!(x.iter().all(|x| x.is_finite() && x.abs() <= 4.0), "{text}");
                    for p in &ports {
                        assert!(p.iter().all(|x| x.is_finite() && x.abs() <= 4.0), "{text}");
                    }
                    let end = if hz < 400.0 { &x[..] } else { &x[400_000..] };
                    let zero = end.iter().filter(|x| x.abs() < 1.0e-7).count();
                    assert!(zero < end.len() / 2, "{text} sits on zero");
                    // A logistic map may settle on one value, as long as it isn't zero.
                    if depth >= 0.6 {
                        let mean = end.iter().sum::<f32>() / end.len() as f32;
                        let moved = end.iter().any(|x| (x - mean).abs() > 0.02);
                        assert!(moved, "{text} stands still");
                    }
                }
            }
        }
    }

    #[test]
    fn rates_follow_frequency() {
        let changes = |label: &str| {
            let (x, _) = run(label, 48_000, 48_000.0);
            x.windows(2).filter(|w| w[0] != w[1]).count() as i32
        };
        assert!((changes("LOGISTIC\nFREQ 50\nDEPTH 1") - 50).abs() <= 1);
        assert!((changes("CRACKLE\nFREQ 300\nDEPTH 0.9") - 300).abs() <= 3);
        // An even wave at 100 Hz has the same shape a period later.
        let (x, _) = run("GENDY\nFREQ 100\nDEPTH 0\nSPREAD 0", 48_000, 48_000.0);
        for i in 9_600..20_000 {
            assert!((x[i] - x[i + 480]).abs() < 0.02, "{i}");
        }
        let (a, _) = run(
            "GENDY\nGAIN 1\nFREQ 100\nDEPTH 0.5\nSPREAD 0",
            48_000,
            48_000.0,
        );
        assert!((9_600..20_000).any(|i| (a[i] - a[i + 480]).abs() > 0.2));
        // Twice the frequency, about twice the turns.
        let turns = |hz: f32| {
            let (_, ports) = run(&format!("LORENZ\nFREQ {hz}"), 480_000, 48_000.0);
            ports
                .windows(2)
                .filter(|w| {
                    w[0][Output::Right as usize] <= 0.0 && w[1][Output::Right as usize] > 0.0
                })
                .count() as f32
        };
        let (slow, fast) = (turns(20.0), turns(40.0));
        assert!((150.0..300.0).contains(&slow), "{slow}");
        assert!((fast / slow - 2.0).abs() < 0.2, "{fast} {slow}");
    }
}
