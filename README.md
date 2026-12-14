# m-parser

[![Crates.io](https://img.shields.io/crates/v/m-parser.svg)](https://crates.io/crates/m-parser)
[![docs.rs](https://docs.rs/m-parser/badge.svg)](https://docs.rs/m-parser)
[![CI](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Parser for Safaricom M-Pesa full PDF statements.

Reads encrypted or unencrypted M-Pesa PDF statements from any `std::io::Read` source into a
structured `Statement` containing customer metadata, the summary table and individual
transactions. Rows can be narrowed with `TransactionFilter` and exported as CSV, Markdown, HTML,
JSON or XLSX.

## Installation

```sh
cargo add m-parser
```

Enable the optional JSON and Excel exporters:

```sh
cargo add m-parser --features json,xlsx
```

## Quick start

```rust
use std::fs::File;
use m_parser::Statement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = File::open("MPESA_Statement.pdf")?;
    let statement = Statement::new(file, Some("123456"))?;

    println!("Customer: {}", statement.details().customer_name());
    println!("Total paid in: {}", statement.summary().total().paid_in());
    println!("Transactions: {}", statement.transactions().len());
    Ok(())
}
```

Pass `None` as the password when parsing an unencrypted statement PDF.

## Filtering

`TransactionFilter` keeps the rows that satisfy every active criterion. Receipt numbers,
statuses and details can be matched, completion times can be bounded, and amounts must match the
corresponding column exactly.

```rust
use std::fs::File;
use m_parser::{Statement, TransactionFilter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    let filter = TransactionFilter {
        details: Some("pay bill".to_owned()),
        ..TransactionFilter::default()
    };

    for transaction in filter.run(statement.transactions()) {
        println!("{}: {}", transaction.receipt_no(), transaction.details());
    }
    Ok(())
}
```

## Exporting

`FileFormat` selects a built-in exporter. Implement the `Exporter` trait to add another output
format.

```rust
use std::fs::File;
use m_parser::{
    export::{Exporter, FileFormat},
    Statement,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    let output = FileFormat::Markdown.export(
        Some(statement.details().clone()),
        Some(statement.summary().clone()),
        Some(statement.transactions().clone()),
    )?;

    std::fs::write("statement.md", output)?;
    Ok(())
}
```

## Feature flags

| Feature | Default | Enables                                      |
| :------ | :------ | :------------------------------------------- |
| `json`  | no      | JSON export through `serde_json`             |
| `xlsx`  | no      | Excel workbook export through `rust_xlsxwriter` |

CSV, Markdown and HTML exports are always available.

## Command-line tool

The workspace also contains `m-parser-cli`, which parses, filters and exports a statement in one
step. From a checkout of this repository:

```sh
cargo install --path crates/m-parser-cli
```

```sh
# CSV to a file
m-parser-cli statement.pdf --format csv --output statement.csv

# Markdown on stdout, using a password
m-parser-cli statement.pdf 123456 --format markdown

# Only rows completed from 2026-01-01 onwards that paid money in
m-parser-cli statement.pdf --after 2026-01-01 --paid-out 0
```

Run `m-parser-cli --help` for the full filter list. The CLI enables both optional features, so
every built-in format is available.

## Minimum Supported Rust Version (MSRV)

`m-parser` requires Rust **1.89** or newer (2024 edition).

Increasing the MSRV is treated as a minor-version change (`0.x` releases) or documented in
[CHANGELOG.md](CHANGELOG.md).

## Contributing

Contributions are welcome. Before opening a pull request, please ensure the following checks pass:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
cargo test --doc
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
```

## License

Licensed under the [MIT License](LICENSE).
