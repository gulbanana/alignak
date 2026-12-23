//! Numbers as text, and text as numbers.

use std::str::FromStr;

use super::power::to_tenth;

/// An amount or rate, with at most three decimal places.
pub fn quantity(value: f64) -> String {
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Power without a sign, and nothing for 0.
pub fn power(megawatts: f64) -> String {
    let megawatts = to_tenth(megawatts.abs());
    if megawatts == 0.0 {
        String::new()
    } else if megawatts < 1000.0 {
        format!("{megawatts:.1} MW")
    } else {
        format!("{:.1} GW", to_tenth(megawatts / 1000.0))
    }
}

/// Power used by a facility or machine, with a `+` if it generates.
pub fn usage(megawatts: f64) -> String {
    let sign = if to_tenth(megawatts) < 0.0 { "+" } else { "" };
    format!("{sign}{}", power(megawatts))
}

/// Power to spare, with a `+`, or a `-` for a deficit.
pub fn surplus(megawatts: f64) -> String {
    let rounded = to_tenth(megawatts);
    if rounded == 0.0 {
        return "0.0 MW".into();
    }
    let sign = if rounded > 0.0 { '+' } else { '-' };
    format!("{sign}{}", power(rounded))
}

/// A number of machines or a rate, unless it is negative, infinite or NaN.
pub fn parse_amount(text: &str) -> Option<f64> {
    let value: f64 = strip(text).parse().ok()?;
    // `abs` only affects -0, which would display its sign.
    (value.is_finite() && value >= 0.0).then_some(value.abs())
}

/// A whole number. The type decides whether it may be negative.
pub fn parse_whole<T: FromStr>(text: &str) -> Option<T> {
    strip(text).parse().ok()
}

fn strip(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantities_have_at_most_three_decimals() {
        for (value, text) in [
            (0.0, "0"),
            (30.0, "30"),
            (100.0, "100"),
            (1200.0, "1200"),
            (4.5, "4.5"),
            (12.0625, "12.062"),
            (0.1 + 0.2, "0.3"),
            (99.9999, "100"),
            (0.0004, "0"),
            (0.0005, "0.001"),
        ] {
            assert_eq!(quantity(value), text);
        }
    }

    #[test]
    fn power_text() {
        for (megawatts, text) in [
            (0.0, ""),
            (137.6, "137.6 MW"),
            (12.0, "12.0 MW"),
            (999.9, "999.9 MW"),
            (999.96, "1.0 GW"),
            (1000.0, "1.0 GW"),
            (1449.0, "1.4 GW"),
            (-187.5, "187.5 MW"),
        ] {
            assert_eq!(power(megawatts), text);
        }
    }

    #[test]
    fn signed_power_text() {
        assert_eq!(usage(137.6), "137.6 MW");
        assert_eq!(usage(-187.5), "+187.5 MW");
        assert_eq!(usage(0.0), "");
        assert_eq!(surplus(215.0), "+215.0 MW");
        assert_eq!(surplus(-2190.0), "-2.2 GW");
        assert_eq!(surplus(0.0), "0.0 MW");
        assert_eq!(surplus(-1e-13), "0.0 MW");
    }

    #[test]
    fn amounts_ignore_spaces_and_commas() {
        for (text, value) in [
            ("1,200", 1200.0),
            (" 1 200.5 ", 1200.5),
            ("4.5", 4.5),
            (".5", 0.5),
            ("0", 0.0),
        ] {
            assert_eq!(parse_amount(text), Some(value));
        }
        assert!(parse_amount("-0").unwrap().is_sign_positive());
    }

    #[test]
    fn bad_amounts_are_rejected() {
        for text in [
            "", " ", "abc", "1.2.3", "-1", "NaN", "inf", "infinity", "-inf", "1e999",
        ] {
            assert_eq!(parse_amount(text), None, "{text}");
        }
    }

    #[test]
    fn whole_numbers() {
        assert_eq!(parse_whole::<u32>("1,200"), Some(1200));
        assert_eq!(parse_whole::<i32>(" -75"), Some(-75));
        for text in ["", "-1", "1.5", "NaN", "inf", "99999999999"] {
            assert_eq!(parse_whole::<u32>(text), None, "{text}");
        }
    }
}
