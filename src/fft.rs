//! A small radix-2 FFT. Plans allocate while preparing; transforms don't.
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    pub re: f32,
    pub im: f32,
}
impl Complex {
    pub fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    pub fn magnitude(self) -> f32 {
        self.re.hypot(self.im)
    }
}
impl std::ops::Mul for Complex {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self::new(
            self.re * b.re - self.im * b.im,
            self.re * b.im + self.im * b.re,
        )
    }
}

pub struct Fft {
    twiddles: Vec<Complex>,
}
impl Fft {
    /// `size` is a power of two.
    pub fn new(size: usize) -> Self {
        assert!(size.is_power_of_two());
        Self {
            twiddles: (0..size / 2)
                .map(|i| {
                    let angle = -TAU * i as f32 / size as f32;
                    Complex::new(angle.cos(), angle.sin())
                })
                .collect(),
        }
    }
    pub fn forward(&self, data: &mut [Complex]) {
        let n = data.len();
        assert_eq!(n, self.twiddles.len() * 2);
        let shift = usize::BITS - n.trailing_zeros();
        for i in 1..n {
            let j = i.reverse_bits() >> shift;
            if i < j {
                data.swap(i, j);
            }
        }
        let mut half = 1;
        while half < n {
            let step = n / (2 * half);
            for start in (0..n).step_by(2 * half) {
                for i in 0..half {
                    let a = data[start + i];
                    let b = data[start + i + half] * self.twiddles[i * step];
                    data[start + i] = Complex::new(a.re + b.re, a.im + b.im);
                    data[start + i + half] = Complex::new(a.re - b.re, a.im - b.im);
                }
            }
            half *= 2;
        }
    }
    /// Scaled, so it undoes `forward`.
    pub fn inverse(&self, data: &mut [Complex]) {
        for x in data.iter_mut() {
            x.im = -x.im;
        }
        self.forward(data);
        let scale = 1.0 / data.len() as f32;
        for x in data.iter_mut() {
            *x = Complex::new(x.re * scale, -x.im * scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_a_tone_and_returns_to_the_start() {
        for size in [8, 256, 2048] {
            let fft = Fft::new(size);
            let input: Vec<_> = (0..size)
                .map(|i| {
                    let angle = TAU * 3.0 * i as f32 / size as f32;
                    Complex::new(angle.sin() + 0.25, 0.0)
                })
                .collect();
            let mut data = input.clone();
            fft.forward(&mut data);
            let n = size as f32;
            assert!((data[0].re - 0.25 * n).abs() < 0.01 * n);
            assert!((data[3].im + 0.5 * n).abs() < 0.01 * n);
            assert!(data[2].magnitude() < 0.001 * n);
            fft.inverse(&mut data);
            for (a, b) in data.iter().zip(&input) {
                assert!((a.re - b.re).abs() < 1e-4 && a.im.abs() < 1e-4);
            }
        }
    }
}
