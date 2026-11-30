//! Shapes of freehand lines, and the tables made from them while preparing a graph.
use crate::{
    model::Point,
    parser::{Kind, Module},
    response,
    wavetable::{self, Cycle},
};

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

/// What a voice reads while playing. Never changed by the audio thread.
pub enum Table {
    None,
    /// One pass, 0…1.
    Time(Vec<f32>),
    Cycle(Box<Cycle>),
    /// Impulse response of a filter.
    Filter(Vec<f32>),
    Transfer(response::Transfer),
    /// Gain of every bin.
    Spectrum(Vec<f32>),
}
impl Table {
    pub fn prepare(m: &Module, rate: f32) -> Self {
        let Some(stroke) = &m.drawn else {
            return Self::None;
        };
        match m.kind {
            Kind::LineWave => {
                let mut cycle = stroke.over_time(wavetable::SIZE);
                close(&mut cycle);
                Self::Cycle(Box::new(Cycle::new(&cycle)))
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
