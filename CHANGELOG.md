# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-16

(`m-parser` `0.4.0` and `m-parser-cli` `0.4.0`.)

### Added

- `AmountFilter`: the amount query `N`, `=N`, `>N`, `>=N`, `<N`, `<=N` or `LO..HI`
  (inclusive; commas and spaces allowed).
- `Error::AmountFilterParseError` for a query that is not an amount query.

### Changed

- **Breaking:** `TransactionFilter`'s `paid_in`, `paid_out` and `balance` fields are now
  `Option<AmountFilter>` instead of `Option<Money>`, so they support comparisons and ranges as
  well as exact matches. Paid-out bounds lose their sign, so `-60` still matches `60`.
- `m-parser-cli` (`0.4.0`) `--paid-in`, `--paid-out` and `--balance` accept the same queries.

## [0.3.1] - 2026-12-14

### Changed

- `m-parser-cli` now ships its own README, description and `rust-version` metadata instead of
  reusing the library's.

## [0.3.0] - 2026-12-14

### Added

- `TransactionFilter` for selecting transaction rows by receipt number, completion time,
  details, status, paid-in amount, paid-out amount and balance.
- `export` module with CSV, Markdown and HTML exporters, `FileFormat` name parsing and the
  `Exporter` trait for custom output formats.
- `json` and `xlsx` features enabling JSON and Excel workbook exports.
- `Details::fields` iterator over formatted statement metadata for exporters.
- `m-parser-cli` command-line tool for parsing, filtering and exporting statements.

### Changed

- `TransactionType` now implements `From<&str>`; unknown labels still map to
  `TransactionType::Other`.

## [0.2.0] - 2026-12-13

### Added

- `Statement::new` parser for encrypted and unencrypted Safaricom M-Pesa PDF statements.
- Customer metadata (`Details`, `StatementPeriod`, `RequestDate`), summary table (`Summary`,
  `SummaryRow`, `SummaryTotal`, `TransactionType`), and transaction row (`Transaction`,
  `TransactionStatus`, `TransactionCompletionTime`, `Money`) representations with `serde::Serialize`
  support.
- Parallel page decoding and font `/ToUnicode` CMap extraction via `lopdf` and `rayon`.

[Unreleased]: https://github.com/retepmwita/m-parser/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/retepmwita/m-parser/releases/tag/v0.4.0
[0.3.1]: https://github.com/retepmwita/m-parser/releases/tag/v0.3.1
[0.3.0]: https://github.com/retepmwita/m-parser/releases/tag/v0.3.0
[0.2.0]: https://github.com/retepmwita/m-parser/releases/tag/v0.2.0
