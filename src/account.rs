use crate::transaction::TransactionType;
use crate::types::{Amount, ClientID};
use serde::Serialize;
use std::ops::{AddAssign, SubAssign};

/// The total funds that are available for trading, staking, withdrawal, etc.
/// This should be equal to the total - held amounts
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(transparent)]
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
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(transparent)]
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
#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(transparent)]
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
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
#[serde(transparent)]
pub struct Locked(pub bool);

#[derive(Debug, Default, Clone, Serialize)]
pub struct Account {
    pub available: Available,
    pub held: Held,
    pub total: Total,
    pub locked: Locked,
}

/// an output record for a client's balance
#[derive(Debug)]
pub struct Balance {
    pub client: ClientID,
    pub account: Account,
}

impl Serialize for Balance {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("Balance", 5)?;
        state.serialize_field("client", &self.client)?;
        state.serialize_field("available", &self.account.available)?;
        state.serialize_field("held", &self.account.held)?;
        state.serialize_field("total", &self.account.total)?;
        state.serialize_field("locked", &self.account.locked)?;
        state.end()
    }
}

impl Balance {
    pub fn new(client: ClientID, account: Account) -> Self {
        Self { client, account }
    }
}

impl Account {
    pub fn is_locked(&self) -> bool {
        self.locked.0
    }

    pub fn lock(&mut self) {
        self.locked = Locked(true);
    }

    pub fn apply_deposit(&mut self, amount: Amount) {
        self.available += amount;
        self.total += amount;
    }

    pub fn apply_withdrawal(&mut self, amount: Amount) -> bool {
        if self.available.0 >= amount {
            self.available -= amount;
            self.total -= amount;
            true
        } else {
            false
        }
    }

    pub fn apply_dispute(&mut self, amount: Amount) {
        self.available -= amount;
        self.held += amount;
    }

    pub fn apply_resolve(&mut self, amount: Amount) {
        self.held -= amount;
        self.available += amount;
    }

    pub fn apply_chargeback(&mut self, amount: Amount, original_type: TransactionType) {
        if original_type == TransactionType::Deposit {
            self.held -= amount;
            self.total -= amount;
        }
        self.lock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Amount;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    #[test]
    fn test_account_default() {
        let account = Account::default();
        assert_eq!(account.available.0.0, Decimal::ZERO);
        assert_eq!(account.held.0.0, Decimal::ZERO);
        assert_eq!(account.total.0.0, Decimal::ZERO);
        assert!(!account.locked.0);
    }

    #[test]
    fn test_account_apply_deposit() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.5").unwrap());
        assert_eq!(account.available.0, Amount::from_str("10.5").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.5").unwrap());
    }

    #[test]
    fn test_account_apply_withdrawal_success() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.0").unwrap());
        let success = account.apply_withdrawal(Amount::from_str("4.0").unwrap());
        assert!(success);
        assert_eq!(account.available.0, Amount::from_str("6.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("6.0").unwrap());
    }

    #[test]
    fn test_account_apply_withdrawal_failure() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.0").unwrap());
        let success = account.apply_withdrawal(Amount::from_str("11.0").unwrap());
        assert!(!success);
        assert_eq!(account.available.0, Amount::from_str("10.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.0").unwrap());
    }

    #[test]
    fn test_account_apply_dispute() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.0").unwrap());
        account.apply_dispute(Amount::from_str("10.0").unwrap());
        assert_eq!(account.available.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.held.0, Amount::from_str("10.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.0").unwrap());
    }

    #[test]
    fn test_account_apply_resolve() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.0").unwrap());
        account.apply_dispute(Amount::from_str("10.0").unwrap());
        account.apply_resolve(Amount::from_str("10.0").unwrap());
        assert_eq!(account.available.0, Amount::from_str("10.0").unwrap());
        assert_eq!(account.held.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.0").unwrap());
    }

    #[test]
    fn test_account_apply_chargeback() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.0").unwrap());
        account.apply_dispute(Amount::from_str("10.0").unwrap());
        account.apply_chargeback(Amount::from_str("10.0").unwrap(), TransactionType::Deposit);
        assert_eq!(account.available.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.held.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("0.0").unwrap());
        assert!(account.is_locked());
    }

    #[test]
    fn test_account_apply_chargeback_withdrawal() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("20.0").unwrap());
        // Withdrawal of 10.0
        account.apply_withdrawal(Amount::from_str("10.0").unwrap());
        // Dispute the withdrawal (10.0)
        account.apply_dispute(Amount::from_str("10.0").unwrap());

        // At this point:
        // available = 20 - 10 - 10 = 0
        // held = 10
        // total = 10
        assert_eq!(account.available.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.held.0, Amount::from_str("10.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.0").unwrap());

        // Chargeback the withdrawal
        account.apply_chargeback(
            Amount::from_str("10.0").unwrap(),
            TransactionType::Withdrawal,
        );

        // For withdrawal, apply_chargeback only locks the account.
        // It does NOT modify held or total because they were already reduced during withdrawal/dispute?
        // Wait, let's check the implementation:
        /*
        pub fn apply_chargeback(&mut self, amount: Amount, original_type: TransactionType) {
            if original_type == TransactionType::Deposit {
                self.held -= amount;
                self.total -= amount;
            }
            self.lock();
        }
        */
        // So available, held, total remain same if NOT Deposit.
        assert_eq!(account.available.0, Amount::from_str("0.0").unwrap());
        assert_eq!(account.held.0, Amount::from_str("10.0").unwrap());
        assert_eq!(account.total.0, Amount::from_str("10.0").unwrap());
        assert!(account.is_locked());
    }

    #[test]
    fn test_account_is_locked() {
        let mut account = Account::default();
        assert!(!account.is_locked());
        account.lock();
        assert!(account.is_locked());
    }

    #[test]
    fn test_account_apply_withdrawal_insufficient() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("5.0").unwrap());
        assert!(!account.apply_withdrawal(Amount::from_str("10.0").unwrap()));
        assert_eq!(account.available.0, Amount::from_str("5.0").unwrap());
    }

    #[test]
    fn test_balance_serialization() {
        let mut account = Account::default();
        account.apply_deposit(Amount::from_str("10.5").unwrap());
        account.apply_dispute(Amount::from_str("2.0").unwrap());
        // available: 8.5000, held: 2.0000, total: 10.5000, locked: false

        let client_id = ClientID(1);
        let balance = Balance::new(client_id, account);

        let mut wtr = csv::WriterBuilder::new()
            .has_headers(true)
            .from_writer(vec![]);
        wtr.serialize(balance).unwrap();
        let data = String::from_utf8(wtr.into_inner().unwrap()).unwrap();

        let expected = "client,available,held,total,locked\n1,8.5000,2.0000,10.5000,false\n";
        assert_eq!(data, expected);
    }
}
