//! Shapes of freehand lines, and the tables made from them while preparing a graph.
use crate::{
    model::Point,
    parser::{Kind, Module},
    response,
    wavetable::{self, Cycle},
};
use std::sync::Arc;

/// A stroke scaled to its own bounding box: x from 0 left to 1 right, y from 0 at the
/// bottom to 1 at the top. A stroke without height sits at the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    points: Vec<Point>,
}
impl Stroke {
    pub fn new(points: &[Point]) -> Option<Self> {
        let first = *points.first()?;
        let (mut low, mut high) = (first, first);
        for p in points {
            for axis in 0..2 {
                low[axis] = low[axis].min(p[axis]);
                high[axis] = high[axis].max(p[axis]);
            }
        }
        let (width, height) = (high[0] - low[0], high[1] - low[1]);
        Some(Self {
            points: points
                .iter()
                .map(|p| {
                    [
                        if width < 1.0 {
                            0.0
                        } else {
                            (p[0] - low[0]) / width
                        },
                        if height < 1.0 {
                            1.0
                        } else {
                            (high[1] - p[1]) / height
                        },
                    ]
                })
                .collect(),
        })
    }
    /// The stroke as time: where the pen went backwards, time goes on, so a circle is a
    /// full cycle. A stroke drawn from right to left is read from its left end. One
    /// with no width is read along its length.
    pub fn over_time(&self, count: usize) -> Vec<f32> {
        let reversed = self
            .points
            .last()
            .zip(self.points.first())
            .is_some_and(|(last, first)| first[0] - last[0] > 0.5);
        let points: Vec<_> = if reversed {
            self.points.iter().rev().collect()
        } else {
            self.points.iter().collect()
        };
        let flat = points.windows(2).all(|p| p[0][0] == p[1][0]);
        let mut time = 0.0;
        let mut timed = vec![(0.0, points[0][1])];
        for p in points.windows(2) {
            time += (p[1][if flat { 1 } else { 0 }] - p[0][if flat { 1 } else { 0 }]).abs();
            timed.push((time, p[1][1]));
        }
        sample(&timed, count, time)
    }
    /// The stroke as a function of x: where it passes the same x again, the later part
    /// of the stroke counts.
    pub fn over_x(&self, count: usize) -> Vec<f32> {
        let mut values = vec![None; count];
        let last = (count - 1) as f32;
        for p in self.points.windows(2) {
            let (a, b) = if p[0][0] <= p[1][0] {
                (p[0], p[1])
            } else {
                (p[1], p[0])
            };
            let (from, to) = (a[0] * last, b[0] * last);
            for (i, value) in values
                .iter_mut()
                .enumerate()
                .take(to.floor() as usize + 1)
                .skip(from.ceil() as usize)
            {
                let t = if to > from {
                    (i as f32 - from) / (to - from)
                } else {
                    1.0
                };
                *value = Some(a[1] + (b[1] - a[1]) * t);
            }
        }
        // Only a dot, or a stroke without width, leaves gaps.
        let mut current = self.points[0][1];
        values
            .into_iter()
            .map(|v| {
                current = v.unwrap_or(current);
                current
            })
            .collect()
    }
}

fn sample(timed: &[(f32, f32)], count: usize, total: f32) -> Vec<f32> {
    let mut i = 0;
    (0..count)
        .map(|n| {
            if n + 1 == count {
                // Even a drop straight down at the end is reached.
                return timed[timed.len() - 1].1;
            }
            let at = total * n as f32 / (count - 1).max(1) as f32;
            while i + 2 < timed.len() && timed[i + 1].0 < at {
                i += 1;
            }
            let (a, b) = (timed[i], timed[(i + 1).min(timed.len() - 1)]);
            if b.0 > a.0 {
                a.1 + (b.1 - a.1) * ((at - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
            } else {
                b.1
            }
        })
        .collect()
}

/// Where the ends of a cycle don't meet, its last part leads back to the start.
fn close(cycle: &mut [f32]) {
    let part = cycle.len() / 32;
    let from = cycle.len() - part;
    let gap = cycle[0] - cycle[cycle.len() - 1];
    for (i, v) in cycle[from..].iter_mut().enumerate() {
        let t = (i + 1) as f32 / part as f32;
        *v += gap * t * t * (3.0 - 2.0 * t);
    }
}

pub const TIME_POINTS: usize = 2048;
const CURVE_POINTS: usize = 1025;

/// How many partials a drawn sound has.
pub const PARTIALS: usize = 64;

/// A sum of partials whose levels glide to the drawn ones.
pub struct Additive {
    levels: Option<[f32; PARTIALS]>,
    scale: f32,
    phase: f64,
}
impl Default for Additive {
    fn default() -> Self {
        Self {
            levels: None,
            scale: 0.0,
            phase: 0.0,
        }
    }
}
impl Additive {
    /// `step` is the part of the fundamental's cycle moved per sample.
    pub fn process(&mut self, drawn: &[f32; PARTIALS], step: f32, rate: f32) -> f32 {
        // Equally loud whatever is drawn.
        let power: f32 = drawn.iter().map(|x| x * x).sum();
        let scale = if power > 1.0e-6 {
            power.sqrt().recip()
        } else {
            0.0
        };
        if self.levels.is_none() {
            self.scale = scale;
        }
        let k = 1.0 - (-1.0 / (0.01 * rate)).exp();
        self.scale += k * (scale - self.scale);
        let levels = self.levels.get_or_insert(*drawn);
        // Each partial is the one before, turned on by the first.
        let angle = self.phase * std::f64::consts::TAU;
        let (sin, cos) = angle.sin_cos();
        let (mut s, mut c) = (sin, cos);
        let mut sum = 0.0f64;
        for (i, (level, drawn)) in levels.iter_mut().zip(drawn).enumerate() {
            *level += k * (drawn - *level);
            let n = (i + 1) as f32;
            // Gone before half the rate, without a jump when the pitch moves.
            let room = ((0.49 - n * step.abs()) * 50.0).clamp(0.0, 1.0);
            if room <= 0.0 {
                // Those above are out of reach too, but still glide.
                continue;
            }
            // Every other pair upside down, which keeps the peaks apart.
            let sign = if i % 4 < 2 { 1.0 } else { -1.0 };
            sum += s * (*level * room) as f64 * sign;
            (s, c) = (s * cos + c * sin, c * cos - s * sin);
        }
        self.phase = (self.phase + step as f64).rem_euclid(1.0);
        sum as f32 * self.scale
    }
}

/// What a voice reads while playing. Never changed by the audio thread.
pub enum Table {
    None,
    /// One pass, 0…1.
    Time(Vec<f32>),
    Cycle(Box<Cycle>),
    /// What a WAVETABLE moves through, in order.
    Waves(Arc<Vec<Cycle>>),
    /// Impulse response of a filter.
    Filter(Vec<f32>),
    Transfer(response::Transfer),
    /// Level of every partial.
    Partials(Box<[f32; PARTIALS]>),
    /// Gain of every bin.
    Spectrum(Vec<f32>),
}
impl Table {
    pub fn prepare(m: &Module, rate: f32) -> Self {
        if m.kind == Kind::Wavetable {
            return Self::Waves(waves(m));
        }
        let Some(stroke) = &m.drawn else {
            return Self::None;
        };
        match m.kind {
            Kind::LineWave => {
                let mut cycle = stroke.over_time(wavetable::SIZE);
                close(&mut cycle);
                Self::Cycle(Box::new(Cycle::new(&cycle)))
            }
            Kind::LinePartials => {
                let drawn = stroke.over_x(PARTIALS);
                Self::Partials(Box::new(std::array::from_fn(|i| drawn[i])))
            }
            Kind::LineMotion => Self::Time(stroke.over_time(TIME_POINTS)),
            Kind::LineFilter => Self::Filter(response::filter(&stroke.over_x(CURVE_POINTS), rate)),
            Kind::LineShape => {
                Self::Transfer(response::Transfer::new(&stroke.over_x(CURVE_POINTS)))
            }
            Kind::LineSpectrum => {
                Self::Spectrum(response::spectrum(&stroke.over_x(CURVE_POINTS), rate))
            }
            _ => Self::None,
        }
    }
}

/// Most waves a WAVETABLE holds.
pub const WAVES: usize = 64;

/// The cycles in an audio file: the usual frames of 2048 samples, a short file as one
/// cycle, or pieces of any other recording, evenly spread.
fn cycles(samples: &[f32]) -> Vec<Vec<f32>> {
    let size = wavetable::SIZE;
    if samples.len() < 2 {
        return vec![];
    }
    if samples.len() < 2 * size && samples.len() != size {
        let last = (samples.len() - 1) as f32;
        let mut cycle: Vec<_> = (0..size)
            .map(|i| read(samples, i as f32 / size as f32 * (last + 1.0) / last))
            .collect();
        close(&mut cycle);
        return vec![cycle];
    }
    let frames = samples.len() / size;
    let count = frames.min(WAVES);
    (0..count)
        .map(|i| {
            let frame = i * (frames - 1) / (count - 1).max(1);
            let mut cycle = samples[frame * size..(frame + 1) * size].to_vec();
            if !samples.len().is_multiple_of(size) {
                close(&mut cycle);
            }
            cycle
        })
        .collect()
}

type Waves = (Option<Arc<crate::media::Prepared>>, Arc<Vec<Stroke>>);
thread_local! {
    /// Turning a knob prepares a new graph, and the same waves with it.
    static RECENT: std::cell::RefCell<Vec<(Waves, Arc<Vec<Cycle>>)>> = const { std::cell::RefCell::new(vec![]) };
}
fn waves(m: &Module) -> Arc<Vec<Cycle>> {
    let key = (m.data.clone(), m.waves.clone());
    RECENT.with_borrow_mut(|recent| {
        if let Some(i) = recent.iter().position(|(k, _)| *k == key) {
            let found = recent.remove(i);
            recent.push(found);
        } else {
            let mut points = match m.data.as_ref().map(|d| &d.content) {
                Some(crate::media::Content::Audio { samples, .. }) => cycles(samples),
                _ => vec![],
            };
            for stroke in m.waves.iter() {
                let mut cycle = stroke.over_time(wavetable::SIZE);
                close(&mut cycle);
                points.push(cycle);
            }
            points.truncate(WAVES);
            if points.is_empty() {
                points = own_waves();
            }
            let cycles = points.iter().map(|p| Cycle::new(p)).collect();
            recent.push((key, Arc::new(cycles)));
            if recent.len() > 4 {
                recent.remove(0);
            }
        }
        recent.last().unwrap().1.clone()
    })
}
/// Sine, triangle, saw and square: what a WAVETABLE plays before it is given any.
fn own_waves() -> Vec<Vec<f32>> {
    let shapes: [fn(f32) -> f32; 4] = [
        |t| (t * std::f32::consts::TAU).sin(),
        |t| 1.0 - 4.0 * ((t + 0.25).fract() - 0.5).abs(),
        |t| 1.0 - 2.0 * t,
        |t| if t < 0.5 { 1.0 } else { -1.0 },
    ];
    shapes
        .iter()
        .map(|shape| {
            (0..wavetable::SIZE)
                .map(|i| shape(i as f32 / wavetable::SIZE as f32))
                .collect()
        })
        .collect()
}

/// Reads a table at 0…1 with straight lines between its points.
pub fn read(table: &[f32], at: f32) -> f32 {
    let at = at.clamp(0.0, 1.0) * (table.len() - 1) as f32;
    let i = (at as usize).min(table.len() - 1);
    let next = table[(i + 1).min(table.len() - 1)];
    table[i] + (next - table[i]) * (at - i as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_are_read_as_drawn_whichever_way_they_went() {
        // A ramp up, in screen coordinates, where y points down.
        let ramp: Vec<_> = (0..=10)
            .map(|i| [50.0 + i as f32 * 10.0, 300.0 - i as f32 * 5.0])
            .collect();
        let backwards: Vec<_> = ramp.iter().rev().copied().collect();
        for points in [&ramp, &backwards] {
            let stroke = Stroke::new(points).unwrap();
            for values in [stroke.over_time(101), stroke.over_x(101)] {
                for (i, v) in values.iter().enumerate() {
                    assert!((v - i as f32 / 100.0).abs() < 0.001, "{i}: {v}");
                }
            }
        }
        // A circle is a whole cycle in time.
        let circle: Vec<_> = (0..=200)
            .map(|i| {
                let a = i as f32 / 200.0 * std::f32::consts::TAU;
                [-a.cos() * 80.0, -a.sin() * 80.0]
            })
            .collect();
        let cycle = Stroke::new(&circle).unwrap().over_time(201);
        assert!((cycle[50] - 1.0).abs() < 0.02, "top at a quarter");
        assert!((cycle[150]).abs() < 0.02, "bottom at three quarters");
        assert!((cycle[0] - cycle[200]).abs() < 0.02);
    }

    #[test]
    fn odd_strokes_give_finite_values() {
        for points in [
            vec![[5.0, 5.0]],
            vec![[5.0, 5.0], [5.0, 5.0]],
            vec![[5.0, 0.0], [5.0, 100.0]],
            vec![[0.0, 7.0], [90.0, 7.0]],
            vec![[0.0, 0.0], [10.0, 5.0], [2.0, 9.0], [2.0, 1.0]],
        ] {
            let stroke = Stroke::new(&points).unwrap();
            for values in [stroke.over_time(64), stroke.over_x(64)] {
                assert_eq!(values.len(), 64);
                assert!(
                    values
                        .iter()
                        .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                    "{points:?}: {values:?}"
                );
            }
        }
        assert!(Stroke::new(&[]).is_none());
    }
}
