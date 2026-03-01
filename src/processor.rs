use crate::account::Account;
use crate::transaction::{
    DisputeAction, FinancialTransaction, Transaction, TransactionID, TransactionType,
};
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
        let client_id = transaction.client_id();

        let account = self.accounts.entry(client_id).or_default();
        if account.is_locked() {
            return;
        }

        match transaction {
            Transaction::Financial(ft) => match ft {
                FinancialTransaction::Deposit { id, amount, .. } => {
                    account.apply_deposit(amount);
                    self.recorded_transactions
                        .insert(id, (client_id, TransactionType::Deposit, amount));
                }
                FinancialTransaction::Withdrawal { id, amount, .. } => {
                    if account.apply_withdrawal(amount) {
                        self.recorded_transactions
                            .insert(id, (client_id, TransactionType::Withdrawal, amount));
                    }
                }
            },
            Transaction::Dispute(action) => {
                self.process_dispute_action(action.id(), client_id, action);
            }
        }
    }

    fn process_dispute_action(
        &mut self,
        id: TransactionID,
        client_id: ClientID,
        action: DisputeAction,
    ) {
        let is_disputed = self
            .disputed_transactions
            .get(&client_id)
            .is_some_and(|disputed| disputed.contains(&id));

        if let Some(&(tx_client, tx_type, amount)) = self.recorded_transactions.get(&id) {
            if tx_client != client_id {
                return;
            }

            let account = self.accounts.get_mut(&client_id).unwrap();

            match action {
                DisputeAction::Dispute { .. } if !is_disputed => {
                    account.apply_dispute(amount);
                    self.disputed_transactions
                        .entry(client_id)
                        .or_default()
                        .insert(id);
                }
                DisputeAction::Resolve { .. } if is_disputed => {
                    if tx_type == TransactionType::Deposit {
                        account.apply_resolve(amount);
                    }
                    self.disputed_transactions
                        .get_mut(&client_id)
                        .unwrap()
                        .remove(&id);
                }
                DisputeAction::Chargeback { .. } if is_disputed => {
                    account.apply_chargeback(amount, tx_type);
                    self.disputed_transactions
                        .get_mut(&client_id)
                        .unwrap()
                        .remove(&id);
                }
                _ => {}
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
    use crate::account::Locked;
    use crate::types::Amount;
    use std::str::FromStr;

    fn amt(s: &str) -> Amount {
        Amount::from_str(s).unwrap()
    }

    #[test]
    fn test_processor_accounts_getter() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        let accounts = p.accounts();
        assert_eq!(accounts.len(), 1);
        assert!(accounts.contains_key(&ClientID(1)));
    }

    #[test]
    fn test_processor_deposit() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_withdrawal_success() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Financial(FinancialTransaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("4.0"),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("6.0"));
        assert_eq!(acc.total.0, amt("6.0"));
    }

    #[test]
    fn test_processor_withdrawal_insufficient_funds() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Financial(FinancialTransaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("11.0"),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_dispute_resolve() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Dispute(DisputeAction::Dispute {
            client: ClientID(1),
            id: TransactionID(1),
        }));

        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("10.0"));
        assert_eq!(acc.total.0, amt("10.0"));

        p.process(Transaction::Dispute(DisputeAction::Resolve {
            client: ClientID(1),
            id: TransactionID(1),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
        assert_eq!(acc.total.0, amt("10.0"));
    }

    #[test]
    fn test_processor_dispute_chargeback() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Dispute(DisputeAction::Dispute {
            client: ClientID(1),
            id: TransactionID(1),
        }));
        p.process(Transaction::Dispute(DisputeAction::Chargeback {
            client: ClientID(1),
            id: TransactionID(1),
        }));

        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("0.0"));
        assert_eq!(acc.total.0, amt("0.0"));
        assert_eq!(acc.locked, Locked(true));

        // Try to deposit after lock
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("10.0"),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.total.0, amt("0.0")); // No change
    }

    #[test]
    fn test_processor_dispute_invalid_id() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Dispute(DisputeAction::Dispute {
            client: ClientID(1),
            id: TransactionID(999),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
    }

    #[test]
    fn test_processor_dispute_wrong_client() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        // Client 2 tries to dispute Client 1's transaction
        p.process(Transaction::Dispute(DisputeAction::Dispute {
            client: ClientID(2),
            id: TransactionID(1),
        }));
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
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Dispute(DisputeAction::Resolve {
            client: ClientID(1),
            id: TransactionID(1),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.held.0, amt("0.0"));
    }

    #[test]
    fn test_processor_chargeback_not_disputed() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Dispute(DisputeAction::Chargeback {
            client: ClientID(1),
            id: TransactionID(1),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("10.0"));
        assert_eq!(acc.locked, Locked(false));
    }

    #[test]
    fn test_processor_process_dispute_action_edge_cases() {
        let mut p = Processor::new();
        let client = ClientID(1);
        let id = TransactionID(1);
        let amount = amt("100.0");

        // Record a deposit
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client,
            id,
            amount,
        }));

        // 1. Dispute from different client (ID 2) on client 1's transaction
        p.process_dispute_action(
            id,
            ClientID(2),
            DisputeAction::Dispute {
                client: ClientID(2),
                id,
            },
        );
        assert!(
            !p.disputed_transactions
                .get(&ClientID(2))
                .is_some_and(|d| d.contains(&id)),
            "Different client should not be able to dispute"
        );
        assert_eq!(p.accounts.get(&client).unwrap().held.0, amt("0.0"));

        // 2. Resolve on a non-disputed transaction
        p.process_dispute_action(id, client, DisputeAction::Resolve { client, id });
        assert_eq!(p.accounts.get(&client).unwrap().available.0, amount);
        assert_eq!(p.accounts.get(&client).unwrap().held.0, amt("0.0"));

        // 3. Chargeback on a non-disputed transaction
        p.process_dispute_action(id, client, DisputeAction::Chargeback { client, id });
        assert!(!p.accounts.get(&client).unwrap().is_locked());
        assert_eq!(p.accounts.get(&client).unwrap().total.0, amount);

        // 4. Dispute on a non-existent transaction
        let non_existent = TransactionID(999);
        p.process_dispute_action(
            non_existent,
            client,
            DisputeAction::Dispute {
                client,
                id: non_existent,
            },
        );
        assert!(
            !p.disputed_transactions
                .get(&client)
                .is_some_and(|d| d.contains(&non_existent)),
            "Non-existent transaction should not be disputed"
        );

        // 5. Normal dispute should work
        p.process_dispute_action(id, client, DisputeAction::Dispute { client, id });
        assert!(
            p.disputed_transactions
                .get(&client)
                .is_some_and(|d| d.contains(&id)),
            "Normal dispute should work"
        );
        assert_eq!(p.accounts.get(&client).unwrap().held.0, amount);

        // 6. Redundant dispute (already disputed)
        p.process_dispute_action(id, client, DisputeAction::Dispute { client, id });
        assert_eq!(
            p.accounts.get(&client).unwrap().held.0,
            amount,
            "Redundant dispute should be ignored"
        );

        // 7. Normal resolve should work
        p.process_dispute_action(id, client, DisputeAction::Resolve { client, id });
        assert!(
            !p.disputed_transactions
                .get(&client)
                .is_some_and(|d| d.contains(&id)),
            "Normal resolve should work"
        );
        assert_eq!(p.accounts.get(&client).unwrap().held.0, amt("0.0"));
        assert_eq!(p.accounts.get(&client).unwrap().available.0, amount);
    }

    #[test]
    fn test_processor_withdrawal_dispute() {
        let mut p = Processor::new();
        p.process(Transaction::Financial(FinancialTransaction::Deposit {
            client: ClientID(1),
            id: TransactionID(1),
            amount: amt("10.0"),
        }));
        p.process(Transaction::Financial(FinancialTransaction::Withdrawal {
            client: ClientID(1),
            id: TransactionID(2),
            amount: amt("5.0"),
        }));

        p.process(Transaction::Dispute(DisputeAction::Dispute {
            client: ClientID(1),
            id: TransactionID(2),
        }));
        let acc = p.accounts.get(&ClientID(1)).unwrap();
        assert_eq!(acc.available.0, amt("0.0"));
        assert_eq!(acc.held.0, amt("5.0"));
        assert_eq!(acc.total.0, amt("5.0"));
    }
}
