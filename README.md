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

Prebuilt binaries for the command-line tool and desktop application are attached to
[GitHub Releases](https://github.com/retepmwita/m-parser/releases) for Linux (x86_64), Windows
(x86_64) and macOS (Apple Silicon and Intel).

Or install from crates.io:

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
statuses and details can be matched, completion times can be bounded, and amounts can be filtered
with `AmountFilter` queries (`N`, `=N`, `>N`, `>=N`, `<N`, `<=N`, or inclusive `LO..HI`, with
spaces and commas ignored).

```rust
use std::fs::File;
use m_parser::{AmountFilter, Statement, TransactionFilter};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    let filter = TransactionFilter {
        details: Some("pay bill".to_owned()),
        paid_out: AmountFilter::parse(">=1,000"),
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

The [`m-parser-cli`](crates/m-parser-cli/README.md) crate parses, filters and exports a statement
in one step:

```sh
cargo install m-parser-cli
m-parser-cli statement.pdf --after 2026-01-01 --paid-out 0 --format csv --output statement.csv
```

It supports CSV, Markdown, HTML, JSON and XLSX output and every filter exposed by
`TransactionFilter`. See [crates/m-parser-cli/README.md](crates/m-parser-cli/README.md) for the
full option list and examples.

## Desktop application

The [`m-parser-gui`](crates/m-parser-gui/README.md) crate is a [Slint](https://slint.dev) desktop
application for opening one or more statements, filtering and sorting the transactions table and
exporting the result:

```sh
cargo install m-parser-gui
m-parser-gui
```

It also builds to WebAssembly for the browser. See
[crates/m-parser-gui/README.md](crates/m-parser-gui/README.md) for build instructions.

## Minimum Supported Rust Version (MSRV)

`m-parser` requires Rust **1.95** or newer (2024 edition).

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

`m-parser` and `m-parser-cli` are licensed under the [MIT License](LICENSE).

`m-parser-gui` is licensed under the
[GNU General Public License v3.0](crates/m-parser-gui/LICENSE) because it uses Slint under
GPL-3.0.
