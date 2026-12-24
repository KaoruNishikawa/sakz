//! Choosing tick positions and formatting their labels.

use crate::text::RichText;
use crate::transform::{Interval, Scale};

/// Tick steps tried by the automatic locator, times a power of ten.
const NICE_STEPS: [f64; 5] = [1.0, 2.0, 2.5, 5.0, 10.0];

/// Above or below these powers of ten, labels are scaled and the power is
/// shown once at the end of the axis, as matplotlib does.
const POWER_LIMITS: (i32, i32) = (-5, 6);

const MINUS: char = '\u{2212}';

/// The ticks of one axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ticks {
    /// Labeled ticks.
    pub major: Vec<(f64, RichText)>,
    /// Unlabeled ticks between the major ones.
    pub minor: Vec<f64>,
    /// A factor that applies to all labels, such as `×10⁶`.
    pub offset: Option<RichText>,
}

/// Ticks for an axis showing `lim` on `scale`, with at most about `nbins`
/// intervals between major ticks.
pub fn auto(lim: Interval, scale: Scale, nbins: usize) -> Ticks {
    let (lo, hi) = (lim.0.min(lim.1), lim.0.max(lim.1));
    let nbins = nbins.max(1);
    match scale {
        Scale::Linear => linear(lo, hi, nbins),
        Scale::Log => log(lo, hi, nbins),
    }
}

/// Ticks at the given positions, labeled with `labels` if given.
pub fn fixed(values: &[f64], labels: Option<&[String]>, lim: Interval) -> Ticks {
    let (lo, hi) = (lim.0.min(lim.1), lim.0.max(lim.1));
    let auto_labels = format_linear(values, step_of(values));
    let major = values
        .iter()
        .enumerate()
        .filter(|(_, v)| **v >= lo && **v <= hi)
        .map(|(i, &v)| {
            let label = match labels {
                Some(labels) => RichText::new(labels.get(i).cloned().unwrap_or_default()),
                None => auto_labels.0[i].clone(),
            };
            (v, label)
        })
        .collect();
    Ticks {
        major,
        minor: Vec::new(),
        offset: auto_labels.1,
    }
}

/// The smallest step of 1, 2, 2.5 or 5 times a power of ten that splits a
/// positive `span` into at most `nbins` intervals.
pub(crate) fn nice_step(span: f64, nbins: usize) -> f64 {
    let raw = span / nbins.max(1) as f64;
    let magnitude = 10f64.powf(raw.log10().floor());
    NICE_STEPS
        .iter()
        .map(|s| s * magnitude)
        .find(|s| *s >= raw * (1.0 - 1e-9))
        .unwrap_or(10.0 * magnitude)
}

fn linear(lo: f64, hi: f64, nbins: usize) -> Ticks {
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return Ticks::default();
    }
    let step = nice_step(span, nbins);
    let first = (lo / step - 1e-9).ceil() as i64;
    let last = (hi / step + 1e-9).floor() as i64;
    let values: Vec<f64> = (first..=last).map(|k| k as f64 * step).collect();
    let (labels, offset) = format_linear(&values, step);
    Ticks {
        major: values.into_iter().zip(labels).collect(),
        minor: Vec::new(),
        offset,
    }
}

fn log(lo: f64, hi: f64, nbins: usize) -> Ticks {
    if lo <= 0.0 || !hi.is_finite() || hi <= lo {
        return Ticks::default();
    }
    let (lo_exp, hi_exp) = (lo.log10(), hi.log10());
    let first = (lo_exp - 1e-9).ceil() as i32;
    let last = (hi_exp + 1e-9).floor() as i32;
    let decades = (last - first).max(0) as usize;

    if last < first + 1 {
        // NOTE: Less than two decades are visible, so powers of ten alone
        // would leave the axis nearly unlabeled
        let mut ticks = linear(lo, hi, nbins);
        ticks.minor.clear();
        return ticks;
    }

    let stride = decades.div_ceil(nbins).max(1) as i32;
    let major = (first..=last)
        .filter(|e| (e - first) % stride == 0)
        .map(|e| (scaled_power(1.0, e), format_power(e)))
        .collect();

    let mut minor = Vec::new();
    if stride == 1 {
        for e in (first - 1)..=last {
            for m in 2..=9 {
                let v = scaled_power(m as f64, e);
                if v >= lo && v <= hi {
                    minor.push(v);
                }
            }
        }
    }
    Ticks {
        major,
        minor,
        offset: None,
    }
}

/// `m * 10^e`, divided rather than multiplied for negative `e`, so that
/// values like `0.6` are exact.
fn scaled_power(m: f64, e: i32) -> f64 {
    if e >= 0 {
        m * 10f64.powi(e)
    } else {
        m / 10f64.powi(-e)
    }
}

fn format_power(exponent: i32) -> RichText {
    RichText::power("10", format_exponent(exponent))
}

fn format_exponent(exponent: i32) -> String {
    exponent.to_string().replace('-', &MINUS.to_string())
}

/// The smallest gap between consecutive values, used to choose decimals.
fn step_of(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|d| *d > 0.0)
        .fold(f64::INFINITY, f64::min)
}

/// Format values that are spaced `step` apart, with the same number of
/// decimals each, and a shared power of ten if they are very large or small.
fn format_linear(values: &[f64], step: f64) -> (Vec<RichText>, Option<RichText>) {
    let largest = values.iter().fold(0f64, |m, v| m.max(v.abs()));
    let exponent = if largest > 0.0 {
        largest.log10().floor() as i32
    } else {
        0
    };
    let (scale, offset) = if exponent >= POWER_LIMITS.1 || exponent <= POWER_LIMITS.0 {
        (
            10f64.powi(exponent),
            Some(RichText::power("×10", format_exponent(exponent))),
        )
    } else {
        (1.0, None)
    };

    let decimals = if step.is_finite() && step > 0.0 {
        decimals_for(step / scale)
    } else {
        values
            .iter()
            .map(|v| decimals_for(v.abs() / scale))
            .max()
            .unwrap_or(0)
    };
    let labels = values
        .iter()
        .map(|v| {
            let mut scaled = v / scale;
            if scaled.abs() < 0.5 * 10f64.powi(-(decimals as i32)) {
                // NOTE: Avoid "-0.0"
                scaled = 0.0;
            }
            RichText::plain(format!("{scaled:.decimals$}").replace('-', &MINUS.to_string()))
        })
        .collect();
    (labels, offset)
}

/// The fewest decimals that show `v` exactly, up to 10.
fn decimals_for(v: f64) -> usize {
    (0..10)
        .find(|&d| {
            let scaled = v * 10f64.powi(d as i32);
            (scaled - scaled.round()).abs() < 1e-6 * scaled.abs().max(1.0)
        })
        .unwrap_or(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(ticks: &Ticks) -> Vec<String> {
        ticks
            .major
            .iter()
            .map(|(_, l)| l.to_plain_string())
            .collect()
    }

    #[test]
    fn chooses_nice_linear_steps() {
        let ticks = auto((-0.5, 10.5), Scale::Linear, 9);
        assert_eq!(labels(&ticks), ["0", "2", "4", "6", "8", "10"]);

        let ticks = auto((-1.1, 1.1), Scale::Linear, 9);
        assert_eq!(ticks.major.len(), 9);
        assert_eq!(labels(&ticks)[0], "\u{2212}1.00");
        assert_eq!(labels(&ticks)[4], "0.00");
    }

    #[test]
    fn handles_reversed_limits() {
        let ticks = auto((10.0, 0.0), Scale::Linear, 5);
        assert_eq!(labels(&ticks), ["0", "2", "4", "6", "8", "10"]);
    }

    #[test]
    fn uses_shared_power_for_large_values() {
        let ticks = auto((0.0, 3e7), Scale::Linear, 6);
        assert_eq!(ticks.offset.as_ref().unwrap().to_plain_string(), "×10^7");
        assert_eq!(labels(&ticks)[1], "0.5");
    }

    #[test]
    fn labels_log_decades() {
        let ticks = auto((0.5, 2000.0), Scale::Log, 9);
        assert_eq!(labels(&ticks), ["10^0", "10^1", "10^2", "10^3"]);
        assert!(ticks.minor.contains(&0.6));
        assert!(ticks.minor.contains(&2000.0));
    }

    #[test]
    fn labels_narrow_log_range_linearly() {
        let ticks = auto((2.0, 8.0), Scale::Log, 6);
        assert_eq!(labels(&ticks)[0], "2");
    }

    #[test]
    fn keeps_fixed_ticks_in_view() {
        let names = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let ticks = fixed(&[0.0, 1.0, 5.0], Some(&names), (0.0, 2.0));
        assert_eq!(labels(&ticks), ["a", "b"]);
    }
}
