# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-13

### Added

- `Statement::new` parser for encrypted and unencrypted Safaricom M-Pesa PDF statements.
- Customer metadata (`Details`, `StatementPeriod`, `RequestDate`), summary table (`Summary`,
  `SummaryRow`, `SummaryTotal`, `TransactionType`), and transaction row (`Transaction`,
  `TransactionStatus`, `TransactionCompletionTime`, `Money`) representations with `serde::Serialize`
  support.
- Parallel page decoding and font `/ToUnicode` CMap extraction via `lopdf` and `rayon`.

[Unreleased]: https://github.com/retepmwita/m-parser/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/retepmwita/m-parser/releases/tag/v0.1.0
