# m-parser-cli

[![Crates.io](https://img.shields.io/crates/v/m-parser-cli.svg)](https://crates.io/crates/m-parser-cli)
[![CI](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Command-line tool that parses Safaricom M-Pesa PDF statements, filters transactions, and exports
the result as CSV, Markdown, HTML, JSON or XLSX.

## Installation

```sh
cargo install m-parser-cli
```

Or from a checkout of this repository:

```sh
cargo install --path crates/m-parser-cli
```

## Usage

```text
m-parser-cli [OPTIONS] [FILTERS] <statement.pdf> [password]
```

The password is optional if the statement is unencrypted.

## Examples

```sh
# CSV to stdout
m-parser-cli statement.pdf

# CSV to a file
m-parser-cli statement.pdf --output statement.csv

# Password-protected statement, Markdown to stdout
m-parser-cli statement.pdf 123456 --format markdown

# Write into an existing directory, reusing the statement's file name
m-parser-cli statement.pdf --format html --output exports/

# Transactions completed from 2026-01-01 onwards
m-parser-cli statement.pdf --after 2026-01-01

# Only rows that paid money in, as an Excel workbook
m-parser-cli statement.pdf --paid-out 0 --format xlsx --output paid-in.xlsx

# Transactions with paid-in amounts of at least 1,000
m-parser-cli statement.pdf --paid-in ">=1,000"
```

## Formats

| Format   | Name(s)             | `--output` required |
| :------- | :------------------ | :------------------ |
| CSV      | `csv` (default)     | no                  |
| Markdown | `markdown`, `md`    | no                  |
| HTML     | `html`              | no                  |
| JSON     | `json`              | no                  |
| XLSX     | `xlsx`              | yes                 |

Without `--output`, the export is written to stdout. When `--output` names an existing directory,
the file is named after the input statement with the format's extension.

## Options

| Option                  | Description                                              |
| :---------------------- | :------------------------------------------------------- |
| `-f, --format <format>` | Destination format (default: `csv`)                      |
| `-o, --output <path>`   | Output filename or existing directory                    |
| `-h, --help`            | Print help                                               |

## Filters

Filters are optional and active filters are combined.

| Filter                | Description                                                     |
| :-------------------- | :-------------------------------------------------------------- |
| `--receipt-no <no>`   | Keep matching receipt numbers (repeatable, case-insensitive)    |
| `--before <time>`     | Keep rows completed strictly before `<time>`                    |
| `--after <time>`      | Keep rows completed at or after `<time>`                        |
| `--details <text>`    | Keep rows whose details contain `<text>` (case-insensitive)     |
| `--status <status>`   | Keep matching statuses (repeatable)                             |
| `--paid-in <query>`   | Keep rows matching paid-in amount `<query>`                     |
| `--paid-out <query>`  | Keep rows matching paid-out amount `<query>`                    |
| `--balance <query>`   | Keep rows matching balance `<query>`                            |

`<time>` is `YYYY-MM-DD` or `"YYYY-MM-DD HH:MM:SS"`. A date alone means midnight at the start of
that day. Statuses are `Completed`, `Failed`, `Reversed`, `Pending` and `Cancelled`.

`<query>` is `N`, `=N`, `>N`, `>=N`, `<N`, `<=N` or `LO..HI` (inclusive), and spaces and commas are
ignored (for example `--paid-in ">=1,000"` or `--balance 100..500`). Paid-out amounts are
non-negative, so a paid-out query's bounds lose their sign (`--paid-out 60` and `--paid-out -60`
match the same rows, and range endpoints are ordered). Use `--paid-out 0` to keep only rows that
paid money in.

If no transaction matches, the transaction table is omitted and the statement details and summary
are exported on their own.

## Library

Use the [`m-parser`](https://crates.io/crates/m-parser) crate to parse, filter and export
statements from Rust.

## License

Licensed under the [MIT License](LICENSE).
