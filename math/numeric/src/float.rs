// SPDX-License-Identifier: GPL-3.0-only
use core::{fmt, num::ParseFloatError};

/// Uses the shared number formatter, including the caller's precision, width and signs.
pub struct Float(pub f64);

impl fmt::Display for Float {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_float(self.0, out, false)
    }
}

impl fmt::LowerExp for Float {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_float(self.0, out, true)
    }
}

#[cfg(all(target_os = "none", not(feature = "shared-library")))]
unsafe extern "Rust" {
    #[link_name = "librecalc_float_parse"]
    pub safe fn parse_float(text: &str) -> Result<f64, ParseFloatError>;
    #[link_name = "librecalc_float_fmt"]
    safe fn fmt_float(value: f64, out: &mut fmt::Formatter<'_>, scientific: bool) -> fmt::Result;
}

#[cfg(any(not(target_os = "none"), feature = "shared-library"))]
#[cfg_attr(target_os = "none", unsafe(export_name = "librecalc_float_parse"))]
pub extern "Rust" fn parse_float(text: &str) -> Result<f64, ParseFloatError> {
    text.parse()
}

#[cfg(any(not(target_os = "none"), feature = "shared-library"))]
#[cfg_attr(target_os = "none", unsafe(export_name = "librecalc_float_fmt"))]
extern "Rust" fn fmt_float(
    value: f64,
    out: &mut fmt::Formatter<'_>,
    scientific: bool,
) -> fmt::Result {
    if scientific {
        fmt::LowerExp::fmt(&value, out)
    } else {
        fmt::Display::fmt(&value, out)
    }
}

#[cfg(test)]
mod tests {
    use super::{Float, parse_float};

    #[test]
    fn preserves_float_formatting() {
        for value in [
            0.0,
            -0.0,
            0.1,
            -1.25,
            9.9999,
            f64::MIN_POSITIVE,
            f64::MAX,
            f64::from_bits(1),
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ] {
            assert_eq!(format!("{}", Float(value)), format!("{value}"));
            for digits in [0, 1, 6, 15, 20] {
                assert_eq!(
                    format!("{:.*}", digits, Float(value)),
                    format!("{value:.digits$}")
                );
                assert_eq!(
                    format!("{:.*e}", digits, Float(value)),
                    format!("{value:.digits$e}")
                );
            }
            assert_eq!(
                format!("{:+020.6}", Float(value)),
                format!("{value:+020.6}")
            );
            assert_eq!(
                format!("{:*>24.6e}", Float(value)),
                format!("{value:*>24.6e}")
            );
        }
        for value in [
            0.1_f32,
            -0.0,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            f32::MAX,
        ] {
            for digits in 0..=8 {
                assert_eq!(
                    format!("{:.*}", digits, Float(f64::from(value))),
                    format!("{value:.digits$}")
                );
                assert_eq!(
                    format!("{:.*e}", digits, Float(f64::from(value))),
                    format!("{value:.digits$e}")
                );
            }
        }
    }

    #[test]
    fn preserves_float_parsing() {
        for text in [
            "", ".", "1.25", "-0", "1e-300", "5e-324", "1e400", "NaN", "inf", "1e+", "1.2.3", " 2",
            "2 ", "2junk",
        ] {
            assert_eq!(
                parse_float(text).map(f64::to_bits),
                text.parse::<f64>().map(f64::to_bits)
            );
        }
    }
}
