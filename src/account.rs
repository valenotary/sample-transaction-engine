use crate::types::{Amount, ClientID};
use serde::Serialize;
use std::ops::{AddAssign, SubAssign};

/// The total funds that are available for trading, staking, withdrawal, etc.
/// This should be equal to the total - held amounts
#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Available(pub Amount);

impl AddAssign<Amount> for Available {
    fn add_assign(&mut self, rhs: Amount) {
        self.0 += rhs;
    }
}

impl SubAssign<Amount> for Available {
    fn sub_assign(&mut self, rhs: Amount) {
        self.0 -= rhs;
    }
}

/// The total funds that are held for dispute. This should be equal to
///  total - available amounts
#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Held(pub Amount);

impl AddAssign<Amount> for Held {
    fn add_assign(&mut self, rhs: Amount) {
        self.0 += rhs;
    }
}

impl SubAssign<Amount> for Held {
    fn sub_assign(&mut self, rhs: Amount) {
        self.0 -= rhs;
    }
}

/// The total funds that are available or held. This should be equal to available
// + held
#[derive(Debug, Serialize, Clone, Copy, Default)]
pub struct Total(pub Amount);

impl AddAssign<Amount> for Total {
    fn add_assign(&mut self, rhs: Amount) {
        self.0 += rhs;
    }
}

impl SubAssign<Amount> for Total {
    fn sub_assign(&mut self, rhs: Amount) {
        self.0 -= rhs;
    }
}

/// Whether the account is locked. An account is locked if a charge back occurs
#[derive(Debug, Serialize, Clone, Copy, PartialEq, Default)]
pub struct Locked(pub bool);

/// an output record for a client's balance
#[derive(Debug, Serialize)]
pub struct Balance {
    pub client: ClientID,
    pub available: Available,
    pub held: Held,
    pub total: Total,
    pub locked: Locked,
}

#[derive(Debug, Default, Clone)]
pub struct Account {
    pub available: Available,
    pub held: Held,
    pub total: Total,
    pub locked: Locked,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    #[test]
    fn test_account_default() {
        let account = Account::default();
        assert_eq!(account.available.0.0, Decimal::ZERO);
        assert_eq!(account.held.0.0, Decimal::ZERO);
        assert_eq!(account.total.0.0, Decimal::ZERO);
        assert!(!account.locked.0);
    }

    #[test]
    fn test_available_add_assign() {
        let mut av = Available::default();
        av += Amount(Decimal::new(100, 0));
        assert_eq!(av.0.0, Decimal::new(100, 0));
    }

    #[test]
    fn test_held_add_assign() {
        let mut h = Held::default();
        h += Amount(Decimal::new(50, 0));
        assert_eq!(h.0.0, Decimal::new(50, 0));
    }

    #[test]
    fn test_total_add_assign() {
        let mut t = Total::default();
        t += Amount(Decimal::new(150, 0));
        assert_eq!(t.0.0, Decimal::new(150, 0));
    }
}
