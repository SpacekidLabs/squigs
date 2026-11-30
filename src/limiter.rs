//! The output stage: a stereo look-ahead limiter. Anything below the ceiling passes
//! bit for bit, only delayed; peaks are turned down smoothly before they arrive.

/// Highest output sample, −1 dBFS.
pub const CEILING: f32 = 0.891;
/// Look-ahead, and therefore the delay, in seconds.
const LOOK_AHEAD: f32 = 0.0015;
const RELEASE: f32 = 0.12;

pub struct Limiter {
    delay: Vec<[f32; 2]>,
    /// Gain each delayed sample needs.
    wanted: Vec<f32>,
    /// Smallest wanted gain over the window, after the release.
    held: Vec<f32>,
    cursor: usize,
    current: f32,
    release: f32,
    /// Samples left during which any stored gain may differ from 1.
    active: usize,
}

impl Limiter {
    pub fn new(rate: f32) -> Self {
        let len = ((rate * LOOK_AHEAD) as usize).max(8);
        Self {
            delay: vec![[0.0; 2]; len],
            wanted: vec![1.0; len],
            held: vec![1.0; len],
            cursor: 0,
            current: 1.0,
            release: 1.0 - (-1.0 / (rate * RELEASE)).exp(),
            active: 0,
        }
    }
    /// Delay in samples.
    pub fn latency(&self) -> usize {
        self.delay.len()
    }
    pub fn reset(&mut self) {
        self.delay.fill([0.0; 2]);
        self.wanted.fill(1.0);
        self.held.fill(1.0);
        self.cursor = 0;
        self.current = 1.0;
        self.active = 0;
    }
    pub fn process(&mut self, input: [f32; 2]) -> [f32; 2] {
        let len = self.delay.len();
        let i = self.cursor;
        let input = input.map(|x| if x.is_finite() { x } else { 0.0 });
        let delayed = std::mem::replace(&mut self.delay[i], input);
        let peak = input[0].abs().max(input[1].abs());
        let wanted = if peak > CEILING { CEILING / peak } else { 1.0 };
        self.wanted[i] = wanted;
        self.cursor = (i + 1) % len;
        if wanted < 1.0 {
            // Two windows long: the minimum, then its average.
            self.active = 2 * len;
        }
        if self.active == 0 {
            return delayed;
        }
        // The minimum over the window reaches each peak one window before the peak
        // does; its average over the same window then never exceeds what the peak needs.
        let minimum = self.wanted.iter().copied().fold(wanted, f32::min);
        self.current = if minimum <= self.current {
            minimum
        } else {
            let next = self.current + self.release * (1.0 - self.current);
            if next > 0.998 {
                1.0
            } else {
                next.min(minimum)
            }
        };
        self.held[i] = self.current;
        if self.current < 1.0 {
            self.active = self.active.max(len);
        }
        self.active -= 1;
        let gain = self.held.iter().sum::<f32>() / len as f32;
        delayed.map(|x| (x * gain).clamp(-CEILING, CEILING))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn below_the_ceiling_everything_passes_bit_for_bit() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            let mut limiter = Limiter::new(rate);
            let delay = limiter.latency();
            let input: Vec<_> = (0..5000)
                .map(|i| {
                    let x = (i as f32 * 0.31).sin() * CEILING;
                    [x, -x * 0.5]
                })
                .collect();
            for (i, frame) in input.iter().enumerate() {
                let out = limiter.process(*frame);
                if i >= delay {
                    assert_eq!(out, input[i - delay]);
                }
            }
        }
    }

    #[test]
    fn peaks_never_pass_the_ceiling_and_the_level_returns_afterwards() {
        let mut limiter = Limiter::new(48_000.0);
        let delay = limiter.latency();
        let mut noise = 1u32;
        let mut reached = 0.0f32;
        for i in 0..48_000 {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let x = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let level = [0.5, 3.0, 1e20, f32::INFINITY, 0.1, 40.0][(i / 900) % 6];
            let out = limiter.process([x * level, -x]);
            for y in out {
                assert!(y.abs() <= CEILING, "{y}");
                reached = reached.max(y.abs());
            }
        }
        assert!(reached > CEILING * 0.99);
        for _ in 0..96_000 {
            limiter.process([0.0; 2]);
        }
        assert_eq!(limiter.active, 0);
        limiter.process([0.25, -0.125]);
        for _ in 1..delay {
            limiter.process([0.0; 2]);
        }
        assert_eq!(limiter.process([0.0; 2]), [0.25, -0.125]);
    }

    #[test]
    fn a_loud_steady_tone_is_turned_down_rather_than_distorted() {
        let mut limiter = Limiter::new(48_000.0);
        let out: Vec<f32> = (0..48_000)
            .map(|i| {
                let x = (i as f32 * std::f32::consts::TAU * 441.0 / 48_000.0).sin() * 2.0;
                limiter.process([x; 2])[0]
            })
            .collect();
        // Fit the fundamental over the last half second; the rest is distortion.
        let tail = &out[24_000..];
        let (mut s, mut c, mut power) = (0.0f64, 0.0f64, 0.0f64);
        for (i, &x) in tail.iter().enumerate() {
            let angle = i as f64 * std::f64::consts::TAU * 441.0 / 48_000.0;
            s += x as f64 * angle.sin();
            c += x as f64 * angle.cos();
            power += (x as f64).powi(2);
        }
        let n = tail.len() as f64;
        let fundamental = (s * s + c * c) * 2.0 / n;
        let distortion = ((power - fundamental).max(0.0) / power).sqrt();
        assert!(distortion < 0.02, "{distortion}");
    }
}
