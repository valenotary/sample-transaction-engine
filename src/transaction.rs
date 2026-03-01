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
    Financial(FinancialTransaction),
    Dispute(DisputeAction),
}

#[derive(Debug)]
pub enum FinancialTransaction {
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
}

#[derive(Debug)]
pub enum DisputeAction {
    Dispute { client: ClientID, id: TransactionID },
    Resolve { client: ClientID, id: TransactionID },
    Chargeback { client: ClientID, id: TransactionID },
}

impl Transaction {
    pub fn client_id(&self) -> ClientID {
        match self {
            Transaction::Financial(ft) => ft.client_id(),
            Transaction::Dispute(da) => da.client_id(),
        }
    }

    pub fn id(&self) -> TransactionID {
        match self {
            Transaction::Financial(ft) => ft.id(),
            Transaction::Dispute(da) => da.id(),
        }
    }
}

impl FinancialTransaction {
    pub fn client_id(&self) -> ClientID {
        match self {
            FinancialTransaction::Deposit { client, .. }
            | FinancialTransaction::Withdrawal { client, .. } => *client,
        }
    }

    pub fn id(&self) -> TransactionID {
        match self {
            FinancialTransaction::Deposit { id, .. }
            | FinancialTransaction::Withdrawal { id, .. } => *id,
        }
    }
}

impl DisputeAction {
    pub fn client_id(&self) -> ClientID {
        match self {
            DisputeAction::Dispute { client, .. }
            | DisputeAction::Resolve { client, .. }
            | DisputeAction::Chargeback { client, .. } => *client,
        }
    }

    pub fn id(&self) -> TransactionID {
        match self {
            DisputeAction::Dispute { id, .. }
            | DisputeAction::Resolve { id, .. }
            | DisputeAction::Chargeback { id, .. } => *id,
        }
    }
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
            TransactionType::Deposit => Ok(Transaction::Financial(FinancialTransaction::Deposit {
                client: raw.client,
                id: raw.id,
                amount: raw
                    .amount
                    .ok_or(TransactionParseError::MissingAmount { tx, kind })?,
            })),
            TransactionType::Withdrawal => {
                Ok(Transaction::Financial(FinancialTransaction::Withdrawal {
                    client: raw.client,
                    id: raw.id,
                    amount: raw
                        .amount
                        .ok_or(TransactionParseError::MissingAmount { tx, kind })?,
                }))
            }
            TransactionType::Dispute => Ok(Transaction::Dispute(DisputeAction::Dispute {
                client: raw.client,
                id: raw.id,
            })),
            TransactionType::Resolve => Ok(Transaction::Dispute(DisputeAction::Resolve {
                client: raw.client,
                id: raw.id,
            })),
            TransactionType::Chargeback => Ok(Transaction::Dispute(DisputeAction::Chargeback {
                client: raw.client,
                id: raw.id,
            })),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    #[test]
    fn test_transaction_getters() {
        let client = ClientID(1);
        let id = TransactionID(10);
        let amount = Amount(Decimal::new(100, 2));

        let ft_deposit = FinancialTransaction::Deposit { client, id, amount };
        assert_eq!(ft_deposit.client_id(), client);
        assert_eq!(ft_deposit.id(), id);

        let ft_withdrawal = FinancialTransaction::Withdrawal { client, id, amount };
        assert_eq!(ft_withdrawal.client_id(), client);
        assert_eq!(ft_withdrawal.id(), id);

        let da_dispute = DisputeAction::Dispute { client, id };
        assert_eq!(da_dispute.client_id(), client);
        assert_eq!(da_dispute.id(), id);

        let da_resolve = DisputeAction::Resolve { client, id };
        assert_eq!(da_resolve.client_id(), client);
        assert_eq!(da_resolve.id(), id);

        let da_chargeback = DisputeAction::Chargeback { client, id };
        assert_eq!(da_chargeback.client_id(), client);
        assert_eq!(da_chargeback.id(), id);

        let t_financial = Transaction::Financial(ft_deposit);
        assert_eq!(t_financial.client_id(), client);
        assert_eq!(t_financial.id(), id);

        let t_dispute = Transaction::Dispute(da_dispute);
        assert_eq!(t_dispute.client_id(), client);
        assert_eq!(t_dispute.id(), id);
    }

    #[test]
    fn test_transaction_try_from_deposit() {
        let raw = RawTransaction {
            transaction_type: TransactionType::Deposit,
            client: ClientID(1),
            id: TransactionID(1),
            amount: Some(Amount(Decimal::from_str("1.0").unwrap())),
        };
        let tx = Transaction::try_from(raw).unwrap();
        if let Transaction::Financial(FinancialTransaction::Deposit { client, id, amount }) = tx {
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
        if let Transaction::Financial(FinancialTransaction::Withdrawal { client, id, amount }) = tx
        {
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
        assert!(matches!(
            tx,
            Transaction::Dispute(DisputeAction::Dispute { .. })
        ));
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
        assert!(matches!(
            tx,
            Transaction::Dispute(DisputeAction::Resolve { .. })
        ));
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
        assert!(matches!(
            tx,
            Transaction::Dispute(DisputeAction::Chargeback { .. })
        ));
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
