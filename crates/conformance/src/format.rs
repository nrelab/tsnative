pub fn canonical_number(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".to_owned()
        } else {
            "0".to_owned()
        };
    }

    let exponential = format!("{value:.16e}");
    let (raw_mantissa, exponent_text) = exponential
        .split_once('e')
        .expect("Rust exponential formatting always includes an exponent");
    let exponent = exponent_text
        .parse::<i32>()
        .expect("Rust exponential formatting emits an integer exponent");
    let negative = raw_mantissa.starts_with('-');
    let mut digits = raw_mantissa
        .trim_start_matches('-')
        .chars()
        .filter(|character| character.is_ascii_digit())
        .collect::<String>();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let prefix = if negative { "-" } else { "" };

    if (-4..17).contains(&exponent) {
        return format!("{prefix}{}", fixed_decimal(&digits, exponent));
    }

    let exponent_sign = if exponent < 0 { '-' } else { '+' };
    let magnitude = exponent.unsigned_abs();
    let mantissa = if digits.len() == 1 {
        digits
    } else {
        format!("{}.{}", &digits[..1], &digits[1..])
    };
    format!("{prefix}{mantissa}e{exponent_sign}{magnitude:02}")
}

fn fixed_decimal(digits: &str, exponent: i32) -> String {
    let point = exponent + 1;
    if point <= 0 {
        format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
    } else if point as usize >= digits.len() {
        format!("{digits}{}", "0".repeat(point as usize - digits.len()))
    } else {
        format!(
            "{}.{}",
            &digits[..point as usize],
            &digits[point as usize..]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::canonical_number;

    #[test]
    fn matches_c_percent_g_with_seventeen_significant_digits() {
        assert_eq!(canonical_number(55.0), "55");
        assert_eq!(canonical_number(0.1), "0.10000000000000001");
        assert_eq!(canonical_number(1e6), "1000000");
        assert_eq!(canonical_number(1e20), "1e+20");
        assert_eq!(canonical_number(1e-5), "1.0000000000000001e-05");
        assert_eq!(canonical_number(1e-4), "0.0001");
        assert_eq!(canonical_number(-0.0), "-0");
        assert_eq!(canonical_number(-7.0), "-7");
        assert_eq!(canonical_number(-0.1), "-0.10000000000000001");
    }
}
