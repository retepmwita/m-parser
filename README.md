# m-parser

[![Crates.io](https://img.shields.io/crates/v/m-parser.svg)](https://crates.io/crates/m-parser)
[![docs.rs](https://docs.rs/m-parser/badge.svg)](https://docs.rs/m-parser)
[![CI](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Parser for Safaricom M-Pesa full PDF statements.

Reads encrypted or unencrypted M-Pesa PDF statements from any `std::io::Read` source into a
structured `Statement` containing customer metadata, the summary table and individual
transactions.

## Installation

```sh
cargo add m-parser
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
