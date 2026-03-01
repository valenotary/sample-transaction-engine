use std::ops::{AddAssign, SubAssign};
use std::{env, io};
use thiserror::Error;

// let's just write everything in one file first, then worry about organizing in later commits

// first, lets define the common types that we both need for serialization and deserialization

/// Client identifier.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash)]
struct ClientID(u16);

/// The amount of money involved in a transaction.
/// Uses a fixed-point representation to avoid floating-point precision issues.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Amount(Decimal);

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

impl Amount {
    // TODO: create a from_str method for parsing amounts from input csv
}

// next, let's generate relevant strongly typed wrappers around each component we will be using
// the input .csv's order matters (transactions happen chronologically from top-to-bottom)

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize, Eq, Hash, PartialEq, Clone)]
struct TransactionID(u32);

/// The type of transaction.
#[derive(Debug, Deserialize, Clone)]
#[serde(rename_all = "lowercase")]
#[derive(PartialEq)]
enum TransactionType {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

/// Raw CSV row shape (matches the input file's columns).
#[derive(Debug, Deserialize)]
struct RawTransaction {
    #[serde(rename = "type")]
    transaction_type: TransactionType,
    client: ClientID,
    #[serde(rename = "tx")]
    id: TransactionID,
    #[serde(default)]
    amount: Option<Amount>,
}

/// Transaction that has been validated and parsed.
#[derive(Debug)]
enum Transaction {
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
enum TransactionParseError {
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
        let kind = raw.transaction_type.clone();
        let tx = raw.id.clone();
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
            TransactionType::Dispute => {
                if raw.amount.is_some() {
                    return Err(TransactionParseError::UnexpectedAmount { tx, kind });
                }
                Ok(Transaction::Dispute {
                    client: raw.client,
                    id: raw.id,
                })
            }
            TransactionType::Resolve => {
                if raw.amount.is_some() {
                    return Err(TransactionParseError::UnexpectedAmount { tx, kind });
                }
                Ok(Transaction::Resolve {
                    client: raw.client,
                    id: raw.id,
                })
            }
            TransactionType::Chargeback => {
                if raw.amount.is_some() {
                    return Err(TransactionParseError::UnexpectedAmount { tx, kind });
                }
                Ok(Transaction::Chargeback {
                    client: raw.client,
                    id: raw.id,
                })
            }
        }
    }
}

// now, for the output types

// for the output, as we write it out to stdout, order and whitespace trimming does not matter

/// The total funds that are available for trading, staking, withdrawal, etc.
/// This should be equal to the total - held amounts
#[derive(Debug, Serialize, Clone, Copy, Default)]
struct Available(Amount);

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
struct Held(Amount);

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
struct Total(Amount);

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
#[derive(Debug, Serialize, Clone, Copy, PartialEq)]
struct Locked(bool);

/// an output record for a client's balance
#[derive(Debug, Serialize)]
struct Balance {
    client: ClientID,
    available: Available,
    held: Held,
    total: Total,
    locked: Locked,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // could use a better crate, but this is enough for our purpose
    let args: Vec<String> = env::args().collect();

    let input_file_path = args.get(1).expect("No input file path provided");
    let mut input_csv_reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .trim(csv::Trim::All)
        .from_path(input_file_path)?;
    // we dont need to be space efficient here, we should initialize a hashmap for transactions AND clients

    // this is so we can easily trace, the only ones that are disputable are the ones with amounts associated with them
    let mut recorded_true_transactions: HashMap<
        TransactionID,
        (ClientID, TransactionType, Amount),
    > = HashMap::new();
    let mut disputed_client_transactions: HashMap<ClientID, HashSet<TransactionID>> =
        HashMap::new();
    let mut balances: HashMap<ClientID, (Available, Held, Total, Locked)> = HashMap::new();

    for elem in input_csv_reader.deserialize() {
        let raw: RawTransaction = elem?;
        // ASSUMPTION: once an account is locked/frozen, any other transactions/disputes will be IGNORED.
        if balances.contains_key(&raw.client)
            && balances.get(&raw.client).unwrap().3 == Locked(true)
        {
            continue;
        }
        if raw.transaction_type == TransactionType::Deposit
            || raw.transaction_type == TransactionType::Withdrawal
        {
            recorded_true_transactions.insert(
                raw.id.clone(),
                (
                    raw.client,
                    raw.transaction_type.clone(),
                    raw.amount.unwrap(),
                ),
            );
        }
        let transaction: Transaction = raw
            .try_into()
            // TODO: is there any kind of sane way to handle this? do we retry, save to disk, or panic?
            .map_err(|e| format!("invalid transaction row: {e}"))?;

        match transaction {
            // A deposit is a credit to the client's asset account, meaning it should increase the available and
            // total funds of the client account
            Transaction::Deposit { client, id, amount } => {
                balances
                    .entry(client)
                    .and_modify(|(available, _, total, _)| {
                        *available += amount;
                        *total += amount;
                    })
                    .or_insert((
                        Available(amount),
                        Held::default(),
                        Total::default(),
                        Locked(false),
                    ));
            }
            // A withdraw is a debit to the client's asset account, meaning it should decrease the available and
            // total funds of the client account
            Transaction::Withdrawal {
                client,
                id: _,
                amount,
            } => {
                balances
                    .entry(client)
                    .and_modify(|(available, _, total, _)| {
                        // TODO: this is just a silent fail, should we log something?
                        // TODO: also maybe we should derive partial EQ for these structs...
                        if available.0.0 >= amount.0 {
                            *available -= amount;
                            *total -= amount;
                        }
                    });
            }
            Transaction::Dispute { client, id } => {
                // If the tx specified by the dispute doesn't exist you can ignore it
                // and assume this is an error on our partners side.
                if !recorded_true_transactions.contains_key(&id) {
                    continue;
                }
                // The transaction shouldn't be reversed yet but the associated funds should be held. This means
                // that the clients available funds should decrease by the amount disputed, their held funds should
                // increase by the amount disputed, while their total funds should remain the same.
                disputed_client_transactions
                    .entry(client)
                    .and_modify(|disputed_txs| {
                        disputed_txs.insert(id.clone());
                    });
                let (_, _, amount) = recorded_true_transactions.get(&id).unwrap();
                balances
                    .entry(client)
                    .and_modify(|(available, held, _, _)| {
                        *available -= *amount;
                        *held += *amount;
                    });
            }
            Transaction::Resolve { client, id } => {
                // if the tx specified doesn't exist, or the tx isn't under dispute, you can ignore
                // the resolve and assume this is an error on our partner's side.
                if !recorded_true_transactions.contains_key(&id)
                    || !disputed_client_transactions.contains_key(&client)
                {
                    continue;
                }

                // A resolve represents a resolution to a dispute, releasing the associated held funds. Funds that
                // were previously disputed are no longer disputed. This means that the clients held funds should
                // decrease by the amount no longer disputed, their available funds should increase by the amount
                // no longer disputed, and their total funds should remain the same.
                let (_, _, amount) = recorded_true_transactions.get(&id).unwrap();
                balances
                    .entry(client)
                    .and_modify(|(available, held, _, _)| {
                        *held -= *amount;
                        *available += *amount;
                    });
                disputed_client_transactions
                    .entry(client)
                    .and_modify(|disputed_tx| {
                        disputed_tx.remove(&id);
                    });
            }
            Transaction::Chargeback { client, id } => {
                // Like a resolve, if the tx specified doesn't exist, or the tx isn't under dispute,
                // you can ignore chargeback and assume this is an error on our partner's side.
                if !recorded_true_transactions.contains_key(&id)
                    || !disputed_client_transactions.contains_key(&client)
                {
                    continue;
                }

                // A chargeback is the final state of a dispute and represents the client reversing a transaction.
                // Funds that were held have now been withdrawn. This means that the clients held funds and total
                // funds should decrease by the amount prev

                // ASSUMPTION: once an account is locked/frozen, any other transactions/disputes will be IGNORED.
                let (_, _, amount) = recorded_true_transactions.get(&id).unwrap();
                balances
                    .entry(client)
                    .and_modify(|(_, held, total, locked)| {
                        *held -= *amount;
                        *total -= *amount;
                        *locked = Locked(true);
                    });
                disputed_client_transactions
                    .entry(client)
                    .and_modify(|disputed_tx| {
                        disputed_tx.remove(&id);
                    });
            }
        }
    }

    let mut wtr = csv::Writer::from_writer(io::stdout());
    // header is written automatically by the writer with Serde

    for (client, (available, held, total, locked)) in balances.iter() {
        wtr.serialize(Balance {
            client: *client,
            available: *available,
            held: *held,
            total: *total,
            locked: *locked,
        })
        .expect("somehow could not parse this correctly?");
    }

    Ok(())
}
