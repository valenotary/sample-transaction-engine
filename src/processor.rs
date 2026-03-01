use crate::account::{Account, Locked};
use crate::transaction::{Transaction, TransactionID, TransactionType};
use crate::types::{Amount, ClientID};
use std::collections::{HashMap, HashSet};

pub struct Processor {
    /// Transactions that can be disputed (Deposit or Withdrawal).
    /// Stores (ClientID, Type, Amount).
    recorded_transactions: HashMap<TransactionID, (ClientID, TransactionType, Amount)>,
    /// Tracks which transactions are currently disputed for each client.
    disputed_transactions: HashMap<ClientID, HashSet<TransactionID>>,
    /// Current account balances.
    accounts: HashMap<ClientID, Account>,
}

impl Default for Processor {
    fn default() -> Self {
        Self::new()
    }
}

impl Processor {
    pub fn new() -> Self {
        Self {
            recorded_transactions: HashMap::new(),
            disputed_transactions: HashMap::new(),
            accounts: HashMap::new(),
        }
    }

    pub fn process(&mut self, transaction: Transaction) {
        let client_id = match &transaction {
            Transaction::Deposit { client, .. } => *client,
            Transaction::Withdrawal { client, .. } => *client,
            Transaction::Dispute { client, .. } => *client,
            Transaction::Resolve { client, .. } => *client,
            Transaction::Chargeback { client, .. } => *client,
        };

        // If the account is locked, ignore all further transactions.
        if self
            .accounts
            .get(&client_id)
            .is_some_and(|account| account.locked == Locked(true))
        {
            return;
        }

        match transaction {
            Transaction::Deposit { client, id, amount } => {
                self.recorded_transactions
                    .insert(id, (client, TransactionType::Deposit, amount));
                let account = self.accounts.entry(client).or_default();
                account.available += amount;
                account.total += amount;
            }
            Transaction::Withdrawal { client, id, amount } => {
                let account = self.accounts.entry(client).or_default();
                if account.available.0 >= amount {
                    self.recorded_transactions
                        .insert(id, (client, TransactionType::Withdrawal, amount));
                    account.available -= amount;
                    account.total -= amount;
                }
            }
            Transaction::Dispute { client, id } => {
                let recorded_tx = self.recorded_transactions.get(&id);
                let is_disputed = self
                    .disputed_transactions
                    .get(&client)
                    .is_some_and(|disputed| disputed.contains(&id));

                if let Some(&(tx_client, _, amount)) = recorded_tx {
                    if tx_client == client && !is_disputed {
                        eprintln!("Applying dispute for tx {:?}", id);
                        self.disputed_transactions
                            .entry(client)
                            .or_default()
                            .insert(id);
                        let account = self.accounts.entry(client).or_default();
                        account.available -= amount;
                        account.held += amount;
                    } else if tx_client == client && is_disputed {
                        eprintln!("Already disputed: {:?}", id);
                    }
                }
            }
            Transaction::Resolve { client, id } => {
                let is_disputed = self
                    .disputed_transactions
                    .get(&client)
                    .is_some_and(|disputed| disputed.contains(&id));

                if is_disputed {
                    if let Some(&(_, TransactionType::Deposit, amount)) =
                        self.recorded_transactions.get(&id)
                    {
                        let account = self.accounts.entry(client).or_default();
                        account.held -= amount;
                        account.available += amount;
                    }

                    if let Some(disputed) = self.disputed_transactions.get_mut(&client) {
                        disputed.remove(&id);
                    }
                }
            }
            Transaction::Chargeback { client, id } => {
                let is_disputed = self
                    .disputed_transactions
                    .get(&client)
                    .is_some_and(|disputed| disputed.contains(&id));

                // dont love how this is nested...
                if is_disputed {
                    if let Some(&(_, tx_type, amount)) = self.recorded_transactions.get(&id) {
                        let account = self.accounts.entry(client).or_default();
                        if tx_type == TransactionType::Deposit {
                            account.held -= amount;
                            account.total -= amount;
                        }
                        account.locked = Locked(true);
                        if let Some(disputed) = self.disputed_transactions.get_mut(&client) {
                            disputed.remove(&id);
                        }
                    }
                }
            }
        }
    }

    pub fn accounts(&self) -> &HashMap<ClientID, Account> {
        &self.accounts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Amount;
    use std::str::FromStr;

    fn amt(s: &str) -> Amount {
        Amount::from_str(s).unwrap()
    }

    #[test]
    fn test_processor_deposit() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_withdrawal_success() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("4.0"),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("6.0"));
        assert_eq!(acc.total.0, amt("6.0"));
    }

    #[test]
    fn test_processor_withdrawal_insufficient_funds() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("11.0"),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_dispute_resolve() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Dispute {
            client: ClientID(1),
            id: TransactionID(1),
        });

        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));

        p.process(Transaction::Resolve {
            client: ClientID(1),
            id: TransactionID(1),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_dispute_chargeback() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Dispute {
            client: ClientID(1),
            id: TransactionID(1),
        });
        p.process(Transaction::Chargeback {
            client: ClientID(1),
            id: TransactionID(1),
        });

        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("0.0"));
        assert_eq!(acc.total.0, amt("0.0"));
        assert_eq!(acc.locked, Locked(true));

        // Try to deposit after lock
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("10.0"),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.total.0, amt("0.0")); // No change
    }

    #[test]
    fn test_processor_dispute_invalid_id() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Dispute {
            client: ClientID(1),
            id: TransactionID(999),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
    }

    #[test]
    fn test_processor_dispute_wrong_client() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        // Client 2 tries to dispute Client 1's transaction
        p.process(Transaction::Dispute {
            client: ClientID(2),
            id: TransactionID(1),
        });
        let acc1 = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc1.available.0, amt("10.0"));
        assert!(
            !p.accounts.contains_key(&ClientID(2))
                || p.accounts.get(&ClientID(2)).unwrap().held.0 == amt("0.0")
        );
    }

    #[test]
    fn test_processor_resolve_not_disputed() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Resolve {
            client: ClientID(1),
            id: TransactionID(1),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
    }

    #[test]
    fn test_processor_chargeback_not_disputed() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Chargeback {
            client: ClientID(1),
            id: TransactionID(1),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.locked, Locked(false));
    }

    #[test]
    fn test_processor_withdrawal_dispute() {
        let mut p = Processor::new();
        p.process(Transaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        });
        p.process(Transaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("5.0"),
        });

        // Withdrawal decreases available and total.
        // Dispute on withdrawal: should decrease available by -5 (increase it) and increase held by 5?
        // Wait, if I dispute a withdrawal of 5, it means I'm saying "I didn't withdraw this".
        // So the 5 should be returned to me but held?
        // The spec for dispute says: "increase the client's held funds and decrease the client's available funds by the amount of the transaction".
        // If the transaction was a withdrawal of 5, then amount = 5.
        // held += 5, available -= 5.
        // This seems weird for withdrawal but that's what the code does.

        p.process(Transaction::Dispute {
            client: ClientID(1),
            id: TransactionID(2),
        });
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        // before dispute: available=5, total=5, held=0
        // after dispute: available = 5 - 5 = 0, held = 0 + 5 = 5, total = 5.
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("5.0"));
        assert_eq!(acc.total.0, amt("5.0"));
    }
}
