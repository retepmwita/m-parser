//! Command-line tool for filtering and exporting M-Pesa statements.
//!
//! The tool parses a statement PDF, applies the requested transaction filters, and writes the
//! result to stdout or to the path given with `--output`.

mod args;

use std::{
    io::{self, Write},
    path::Path,
};

use anyhow::{Context, Result, bail};
use args::Args;
use m_parser::{Statement, Transactions, export::Exporter};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> Result<()> {
    let Some(Args {
        format,
        output_path,
        statement_path,
        password,
        filters,
    }) = Args::parse()?
    else {
        return Ok(());
    };

    if format.requires_output_path() && output_path.is_none() {
        bail!("{} format requires an output path", format.extension());
    }

    let output_path = if let Some(path) = output_path {
        if path.is_dir() {
            let file_name = statement_path.file_name().with_context(|| {
                format!(
                    "statement path has no file name: {}",
                    statement_path.display()
                )
            })?;
            Some(path.join(Path::new(file_name).with_extension(format.extension())))
        } else {
            Some(path)
        }
    } else {
        None
    };

    let file = std::fs::File::open(&statement_path)
        .with_context(|| format!("opening statement {}", statement_path.display()))?;

    let (summary, details, transactions) = {
        let statement = Statement::new(file, password.as_deref())
            .with_context(|| format!("parsing statement {}", statement_path.display()))?;

        let summary = statement.summary().clone();
        let details = statement.details().clone();
        let transactions: Transactions = filters.run(statement.transactions());
        (summary, details, transactions)
    };

    let transactions = if transactions.is_empty() {
        None
    } else {
        Some(transactions)
    };

    let output = format
        .export(Some(details), Some(summary), transactions)
        .with_context(|| format!("exporting statement as {}", format.extension()))?;

    if let Some(output_path) = output_path {
        std::fs::write(&output_path, &output)
            .with_context(|| format!("writing output {}", output_path.display()))?;
        let message = format!(
            "{} bytes written to {}\n",
            output.len(),
            output_path.display()
        );
        write_bytes_to_stdout(message.as_bytes()).context("writing status to stdout")?;
    } else {
        write_bytes_to_stdout(&output).context("writing export to stdout")?;
    }

    Ok(())
}

fn write_bytes_to_stdout(bytes: &[u8]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    write_bytes(&mut lock, bytes)
}

fn write_bytes(writer: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    match writer.write_all(bytes) {
        // A downstream pager or pipeline may close early.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, Write};

    use super::write_bytes;

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "closed downstream",
            ))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn treats_broken_pipe_as_success() {
        assert!(write_bytes(&mut BrokenPipeWriter, b"output").is_ok());
    }

    #[test]
    fn writes_all_bytes_to_open_output() {
        let mut output = Vec::new();
        write_bytes(&mut output, b"output").unwrap();
        assert_eq!(output, b"output");
    }
}
