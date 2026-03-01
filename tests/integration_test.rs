use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::HashMap;
use std::io::Write;
use std::process::Command;
use tempfile::NamedTempFile;

#[derive(Debug, Deserialize)]
struct Row {
    client: u16,
    available: Decimal,
    held: Decimal,
    total: Decimal,
    locked: bool,
}

#[test]
fn test_integration_full_flow() {
    let mut input_file = NamedTempFile::new().expect("Failed to create temp file");
    writeln!(input_file, "type, client, tx, amount").unwrap();
    writeln!(input_file, "deposit, 1, 1, 1.0").unwrap();
    writeln!(input_file, "deposit, 2, 2, 2.0").unwrap();
    writeln!(input_file, "deposit, 1, 3, 2.0").unwrap();
    writeln!(input_file, "withdrawal, 1, 4, 1.5").unwrap();
    writeln!(input_file, "withdrawal, 2, 5, 3.0").unwrap(); // should fail

    let output = Command::new("cargo")
        .arg("run")
        .arg("--quiet")
        .arg("--")
        .arg(input_file.path())
        .output()
        .expect("failed to execute process");

    assert!(
        output.status.success(),
        "cargo run failed: status={:?}, stderr={} ",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .from_reader(stdout.as_bytes());

    let mut map: HashMap<u16, Row> = HashMap::new();
    for rec in rdr.deserialize::<Row>() {
        let row = rec.expect("failed to deserialize output row");
        map.insert(row.client, row);
    }

    let c1 = map.get(&1).expect("missing client 1 in output");
    assert_eq!(c1.available, Decimal::new(15, 1)); // 1.5
    assert_eq!(c1.held, Decimal::new(0, 0));
    assert_eq!(c1.total, Decimal::new(15, 1));
    assert!(!c1.locked);

    let c2 = map.get(&2).expect("missing client 2 in output");
    assert_eq!(c2.available, Decimal::new(2, 0));
    assert_eq!(c2.held, Decimal::new(0, 0));
    assert_eq!(c2.total, Decimal::new(2, 0));
    assert!(!c2.locked);
}

#[test]
fn test_integration_dispute_resolve() {
    let mut input_file = NamedTempFile::new().expect("Failed to create temp file");
    writeln!(input_file, "type, client, tx, amount").unwrap();
    writeln!(input_file, "deposit, 1, 1, 10.0").unwrap();
    writeln!(input_file, "deposit, 1, 2, 5.0").unwrap();
    writeln!(input_file, "dispute, 1, 1, ").unwrap(); // amount is optional/ignored

    let output = Command::new("cargo")
        .arg("run")
        .arg("--quiet")
        .arg("--")
        .arg(input_file.path())
        .output()
        .expect("failed to execute process");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rdr = csv::ReaderBuilder::new().from_reader(stdout.as_bytes());
    let mut map: HashMap<u16, Row> = HashMap::new();
    for rec in rdr.deserialize::<Row>() {
        let row = rec.expect("failed to deserialize output row");
        map.insert(row.client, row);
    }

    let c1 = map.get(&1).expect("missing client 1");
    // 10.0 deposited, then 10.0 held. 5.0 remains available.
    assert_eq!(c1.available, Decimal::new(5, 0));
    assert_eq!(c1.held, Decimal::new(10, 0));
    assert_eq!(c1.total, Decimal::new(15, 0));

    // Now resolve
    writeln!(input_file, "resolve, 1, 1, ").unwrap();
    let output = Command::new("cargo")
        .arg("run")
        .arg("--quiet")
        .arg("--")
        .arg(input_file.path())
        .output()
        .expect("failed to execute process");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rdr = csv::ReaderBuilder::new().from_reader(stdout.as_bytes());
    let mut map: HashMap<u16, Row> = HashMap::new();
    for rec in rdr.deserialize::<Row>() {
        let row = rec.expect("failed to deserialize output row");
        map.insert(row.client, row);
    }

    let c1 = map.get(&1).expect("missing client 1");
    assert_eq!(c1.available, Decimal::new(15, 0));
    assert_eq!(c1.held, Decimal::new(0, 0));
    assert_eq!(c1.total, Decimal::new(15, 0));
}

#[test]
fn test_integration_chargeback() {
    let mut input_file = NamedTempFile::new().expect("Failed to create temp file");
    writeln!(input_file, "type, client, tx, amount").unwrap();
    writeln!(input_file, "deposit, 1, 1, 10.0").unwrap();
    writeln!(input_file, "dispute, 1, 1, ").unwrap();
    writeln!(input_file, "chargeback, 1, 1, ").unwrap();
    writeln!(input_file, "deposit, 1, 2, 5.0").unwrap(); // Should be ignored because of lock

    let output = Command::new("cargo")
        .arg("run")
        .arg("--quiet")
        .arg("--")
        .arg(input_file.path())
        .output()
        .expect("failed to execute process");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rdr = csv::ReaderBuilder::new().from_reader(stdout.as_bytes());
    let mut map: HashMap<u16, Row> = HashMap::new();
    for rec in rdr.deserialize::<Row>() {
        let row = rec.expect("failed to deserialize output row");
        map.insert(row.client, row);
    }

    let c1 = map.get(&1).expect("missing client 1");
    assert_eq!(c1.available, Decimal::new(0, 0));
    assert_eq!(c1.held, Decimal::new(0, 0));
    assert_eq!(c1.total, Decimal::new(0, 0));
    assert!(c1.locked);
}

#[test]
fn test_integration_malformed_csv_and_invalid_tx() {
    let mut input_file = NamedTempFile::new().expect("Failed to create temp file");
    // missing header (though our program expects it, let's see how it handles malformed rows with a header)
    writeln!(input_file, "type, client, tx, amount").unwrap();
    writeln!(input_file, "deposit, 1, 1, 10.0").unwrap();
    writeln!(input_file, "invalid_type, 1, 2, 5.0").unwrap(); // Should be logged to stderr and ignored
    writeln!(input_file, "deposit, 1, 3, ").unwrap(); // Missing amount for deposit, should be ignored
    writeln!(input_file, "withdrawal, 1, 4, 2.0").unwrap(); // Should work
    writeln!(input_file, "deposit, 2, 5, 20.0").unwrap();

    let output = Command::new("cargo")
        .arg("run")
        .arg("--quiet")
        .arg("--")
        .arg(input_file.path())
        .output()
        .expect("failed to execute process");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rdr = csv::ReaderBuilder::new().from_reader(stdout.as_bytes());
    let mut map: HashMap<u16, Row> = HashMap::new();
    for rec in rdr.deserialize::<Row>() {
        let row = rec.expect("failed to deserialize output row");
        map.insert(row.client, row);
    }

    let c1 = map.get(&1).expect("missing client 1");
    // Only tx 1 (deposit 10.0) and tx 4 (withdrawal 2.0) should succeed for client 1.
    assert_eq!(c1.available, Decimal::new(8, 0));
    assert_eq!(c1.total, Decimal::new(8, 0));

    let c2 = map.get(&2).expect("missing client 2");
    assert_eq!(c2.available, Decimal::new(20, 0));
}
