# m-parser-gui

[![Crates.io](https://img.shields.io/crates/v/m-parser-gui.svg)](https://crates.io/crates/m-parser-gui)
[![CI](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml/badge.svg)](https://github.com/retepmwita/m-parser/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)

A desktop and web application for reading Safaricom M-Pesa PDF statements. It is built with
[Slint](https://slint.dev) and uses the `m-parser` crate to decrypt and parse statements on your
device.

**Web version:** <https://retepmwita.github.io/m-parser/>

## Features

- Parse one or more M-Pesa PDF statements.
- Read a single statement across **Details & Summary** and **Transactions** views.
- Read multiple statements together, and any files that could not be opened are listed in an alert.
- Filter by receipt, completion time, details, status, and amounts, sort columns, and see totals.
- Export the statement, or only the visible filtered transactions, as CSV, Markdown, HTML, JSON or
  an Excel workbook.

## Installation

Install the desktop application from crates.io:

```sh
cargo install m-parser-gui
```

## Build and Run

### Desktop

From the workspace root:

```sh
cargo run -p m-parser-gui
```

Or build an optimized binary:

```sh
cargo build -p m-parser-gui --release
```

### Web

The web version is built with [Trunk](https://trunk-rs.github.io/trunk/). Install the
WebAssembly target and Trunk:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

Start a local development server from the crate directory:

```sh
cd crates/m-parser-gui
trunk serve --open
```

Or create a release build from the same directory:

```sh
trunk build --release
```

The output is written to `crates/m-parser-gui/dist`.

PDF files are picked with the browser file picker and parsed locally in WebAssembly; no file is
uploaded. Exported statements are downloaded by the browser.

## License

Licensed under the [GNU General Public License v3.0](LICENSE). The crate uses
[Slint](https://slint.dev) under its GPL-3.0 option.
