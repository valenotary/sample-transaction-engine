use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use std::ops::{AddAssign, SubAssign};
use std::str::FromStr;

/// Client identifier.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientID(pub u16);

/// The amount of money involved in a transaction.
/// Uses a fixed-point representation to avoid floating-point precision issues.
#[derive(
    Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord,
)]
pub struct Amount(pub Decimal);

impl Amount {
    pub fn zero() -> Self {
        Self(Decimal::ZERO)
    }
}

impl AddAssign for Amount {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl SubAssign for Amount {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl FromStr for Amount {
    type Err = rust_decimal::Error;

    // according to the guidelines, the amounts are always rounded to 4 decimal places.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let d = Decimal::from_str(s.trim())?;
        let mut clipped = d.round_dp_with_strategy(4, RoundingStrategy::ToZero);
        clipped.rescale(4);
        Ok(Self(clipped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_amount_add_assign() {
        let mut a = Amount::from_str("1.2345").unwrap();
        let b = Amount::from_str("2.3456").unwrap();
        a += b;
        assert_eq!(a, Amount::from_str("3.5801").unwrap());
    }

    #[test]
    fn test_amount_sub_assign() {
        let mut a = Amount::from_str("5.0000").unwrap();
        let b = Amount::from_str("2.0000").unwrap();
        a -= b;
        assert_eq!(a, Amount::from_str("3.0000").unwrap());
    }

    #[test]
    fn test_amount_zero() {
        assert_eq!(Amount::zero().0, Decimal::ZERO);
    }

    #[test]
    fn test_amount_from_str_truncation() {
        // Truncate to 4 decimal places, no rounding up.
        assert_eq!(
            Amount::from_str("1.2345678").unwrap().0,
            Decimal::from_str("1.2345").unwrap()
        );
        assert_eq!(
            Amount::from_str("1.2345999").unwrap().0,
            Decimal::from_str("1.2345").unwrap()
        );
        assert_eq!(
            Amount::from_str("0.00001").unwrap().0,
            Decimal::from_str("0.0000").unwrap()
        );
    }

    #[test]
    fn test_amount_from_str_rescale() {
        // Ensure it always has 4 decimal places even if input has fewer.
        let a = Amount::from_str("1.2").unwrap();
        assert_eq!(a.0.scale(), 4);
        assert_eq!(a.0, Decimal::from_str("1.2000").unwrap());

        let b = Amount::from_str("5").unwrap();
        assert_eq!(b.0.scale(), 4);
        assert_eq!(b.0, Decimal::from_str("5.0000").unwrap());
    }

    #[test]
    fn test_amount_from_str_negative_truncation() {
        // Truncating negative values towards zero.
        assert_eq!(
            Amount::from_str("-1.23456").unwrap().0,
            Decimal::from_str("-1.2345").unwrap()
        );
    }
}
