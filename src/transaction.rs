use crate::types::{Amount, ClientID};
use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Deserialize, Eq, Hash, PartialEq, Clone, Copy)]
pub struct TransactionID(pub u32);

/// The type of transaction.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TransactionType {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

/// Raw CSV row shape (matches the input file's columns).
#[derive(Debug, Deserialize)]
pub struct RawTransaction {
    #[serde(rename = "type")]
    pub transaction_type: TransactionType,
    pub client: ClientID,
    #[serde(rename = "tx")]
    pub id: TransactionID,
    #[serde(default)]
    pub amount: Option<Amount>,
}

/// Transaction that has been validated and parsed.
#[derive(Debug)]
pub enum Transaction {
    Deposit {
        client: ClientID,
        id: TransactionID,
        amount: Amount,
    },
    Withdrawal {
        client: ClientID,
        id: TransactionID,
        amount: Amount,
    },
    Dispute {
        client: ClientID,
        id: TransactionID,
    },
    Resolve {
        client: ClientID,
        id: TransactionID,
    },
    Chargeback {
        client: ClientID,
        id: TransactionID,
    },
}

/// Errors that can occur when validating/parsing a RawTransaction into a Transaction.
#[derive(Debug, Error)]
pub enum TransactionParseError {
    #[error("tx {tx:?} ({kind:?}) missing amount")]
    MissingAmount {
        tx: TransactionID,
        kind: TransactionType,
    },

    #[error("tx {tx:?} ({kind:?}) must not have amount")]
    UnexpectedAmount {
        tx: TransactionID,
        kind: TransactionType,
    },
}

impl TryFrom<RawTransaction> for Transaction {
    type Error = TransactionParseError;

    fn try_from(raw: RawTransaction) -> Result<Self, Self::Error> {
        let kind = raw.transaction_type;
        let tx = raw.id;
        match raw.transaction_type {
            TransactionType::Deposit => Ok(Transaction::Deposit {
                client: raw.client,
                id: raw.id,
                amount: raw
                    .amount
                    .ok_or(TransactionParseError::MissingAmount { tx, kind })?,
            }),
            TransactionType::Withdrawal => Ok(Transaction::Withdrawal {
                client: raw.client,
                id: raw.id,
                amount: raw
                    .amount
                    .ok_or(TransactionParseError::MissingAmount { tx, kind })?,
            }),
            TransactionType::Dispute => Ok(Transaction::Dispute {
                client: raw.client,
                id: raw.id,
            }),
            TransactionType::Resolve => Ok(Transaction::Resolve {
                client: raw.client,
                id: raw.id,
            }),
            TransactionType::Chargeback => Ok(Transaction::Chargeback {
                client: raw.client,
                id: raw.id,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    #[test]
    fn test_transaction_try_from_deposit() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Deposit,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let tx = Transaction::try_from(raw).unwrap();
        if let Transaction::Deposit { client, id, amount } = tx {
            assert_eq!(client, ClientID(1));
            assert_eq!(id, TransactionID(1));
            assert_eq!(amount, Amount(Decimal::from_str("1.0").unwrap()));
        } else {
            panic!("Wrong transaction variant");
        }
    }

    #[test]
    fn test_transaction_try_from_deposit_missing_amount() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Deposit,
            client: ClientID(1),
            id: TransactionID(1),
            amount: None,
        };
        let res = Transaction::try_from(raw);
        assert!(matches!(
            res,
            Err(TransactionParseError::MissingAmount { .. })
        ));
    }

    #[test]
    fn test_transaction_try_from_dispute_unexpected_amount() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Dispute,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let res = Transaction::try_from(raw);
        assert!(res.is_ok(), "Dispute should allow optional amount");
    }

    #[test]
    fn test_transaction_try_from_withdrawal() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Withdrawal,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let tx = Transaction::try_from(raw).unwrap();
        if let Transaction::Withdrawal { client, id, amount } = tx {
            assert_eq!(client, ClientID(1));
            assert_eq!(id, TransactionID(1));
            assert_eq!(amount, Amount(Decimal::from_str("1.0").unwrap()));
        } else {
            panic!("Wrong transaction variant");
        }
    }

    #[test]
    fn test_transaction_try_from_withdrawal_missing_amount() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Withdrawal,
            client: ClientID(1),
            id: TransactionID(1),
            amount: None,
        };
        let res = Transaction::try_from(raw);
        assert!(matches!(
            res,
            Err(TransactionParseError::MissingAmount { .. })
        ));
    }

    #[test]
    fn test_transaction_try_from_dispute() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Dispute,
            client: ClientID(1),
            id: TransactionID(1),
            amount: None,
        };
        let tx = Transaction::try_from(raw).unwrap();
        assert!(matches!(tx, Transaction::Dispute { .. }));
    }

    #[test]
    fn test_transaction_try_from_resolve() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Resolve,
            client: ClientID(1),
            id: TransactionID(1),
            amount: None,
        };
        let tx = Transaction::try_from(raw).unwrap();
        assert!(matches!(tx, Transaction::Resolve { .. }));
    }

    #[test]
    fn test_transaction_try_from_resolve_unexpected_amount() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Resolve,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let res = Transaction::try_from(raw);
        assert!(res.is_ok(), "Resolve should allow optional amount");
    }

    #[test]
    fn test_transaction_try_from_chargeback() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Chargeback,
            client: ClientID(1),
            id: TransactionID(1),
            amount: None,
        };
        let tx = Transaction::try_from(raw).unwrap();
        assert!(matches!(tx, Transaction::Chargeback { .. }));
    }

    #[test]
    fn test_transaction_try_from_chargeback_unexpected_amount() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Chargeback,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let res = Transaction::try_from(raw);
        assert!(res.is_ok(), "Chargeback should allow optional amount");
    }
}
