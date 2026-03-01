use sample_transaction_engine::account::Balance;
use sample_transaction_engine::processor::Processor;
use sample_transaction_engine::transaction::{RawTransaction, Transaction};
use std::{env, io};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();
    let input_file_path = args.get(1).expect("No input file path provided");

    let mut input_csv_reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .trim(csv::Trim::All)
        .from_path(input_file_path)?;

    // tracks all input transactions and generates a list of balances for each client.
    let mut processor = Processor::new();

    // I'm making a strong assumption that if there is any kind of error parsing, we want to abort
    // processing the transaction CSV immediately.
    for result in input_csv_reader.deserialize::<RawTransaction>() {
        match result {
            Ok(raw) => match Transaction::try_from(raw) {
                Ok(transaction) => processor.process(transaction),
                Err(e) => eprintln!("Error parsing transaction: {}", e),
            },
            Err(e) => eprintln!("Error deserializing CSV row: {}", e),
        }
    }

    let mut wtr = csv::Writer::from_writer(io::stdout());
    for (&client_id, account) in processor.accounts() {
        wtr.serialize(Balance {
            client: client_id,
            available: account.available,
            held: account.held,
            total: account.total,
            locked: account.locked,
        })?;
    }
    wtr.flush()?;

    Ok(())
}
