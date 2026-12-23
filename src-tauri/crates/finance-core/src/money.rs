use crate::StoreError;

/// Upper bound for exact integer-cent transport to JavaScript.
pub const MAX_SAFE_CENTS: i64 = 9_007_199_254_740_991;

/// Parse ordinary USD decimal text exactly, without floating-point arithmetic.
/// Zero is valid here; setup-item validation separately requires a positive amount.
pub fn parse_usd_cents(raw: &str) -> Result<i64, StoreError> {
    let invalid = || {
        StoreError::InvalidInput("Enter a nonnegative USD amount with at most two decimal places.")
    };
    let raw = raw.trim();
    let (whole, fraction) = match raw.split_once('.') {
        Some((whole, fraction)) if !fraction.is_empty() && fraction.len() <= 2 => (whole, fraction),
        Some(_) => return Err(invalid()),
        None => (raw, ""),
    };
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(invalid());
    }
    let whole = whole.parse::<i64>().map_err(|_| invalid())?;
    let fractional = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().map_err(|_| invalid())? * 10,
        _ => fraction.parse::<i64>().map_err(|_| invalid())?,
    };
    let cents = whole
        .checked_mul(100)
        .and_then(|n| n.checked_add(fractional))
        .filter(|n| *n <= MAX_SAFE_CENTS)
        .ok_or_else(invalid)?;
    Ok(cents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_decimal_money_and_zero() {
        assert_eq!(parse_usd_cents("0").unwrap(), 0);
        assert_eq!(parse_usd_cents("1250.99").unwrap(), 125099);
        assert_eq!(parse_usd_cents(" 0.1 ").unwrap(), 10);
        assert_eq!(parse_usd_cents("0.01").unwrap(), 1);
        assert_eq!(
            parse_usd_cents("0.1").unwrap() + parse_usd_cents("0.2").unwrap(),
            30
        );
    }

    #[test]
    fn rejects_fractional_cents_and_invalid_amounts() {
        for input in [
            "", " ", ".25", "1.", "-1", "+1", "1.001", "1e2", "1,200", "NaN", "Infinity", "1.2.3",
            "１２",
        ] {
            assert!(parse_usd_cents(input).is_err(), "input: {input}");
        }
    }

    #[test]
    fn exact_transport_bound_and_overflow() {
        assert_eq!(
            parse_usd_cents("90071992547409.91").unwrap(),
            MAX_SAFE_CENTS
        );
        assert!(parse_usd_cents("90071992547409.92").is_err());
        assert!(parse_usd_cents("9223372036854775807").is_err());
        assert!(parse_usd_cents("999999999999999999999999999").is_err());
    }
}
