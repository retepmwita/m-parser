//! Command-line argument parsing for `m-parser-cli`.

use std::{
    ffi::{OsStr, OsString},
    io::Write as _,
    path::PathBuf,
};

use anyhow::{Context, Result, bail};
use m_parser::{TransactionCompletionTime, TransactionFilter, export::FileFormat};

/// Parsed command-line configuration for one statement export.
pub struct Args {
    pub format: FileFormat,
    pub output_path: Option<PathBuf>,
    pub statement_path: PathBuf,
    pub password: Option<String>,
    pub filters: TransactionFilter,
}

impl Args {
    /// Parses the process arguments, returning `None` after printing help.
    ///
    /// # Errors
    ///
    /// Returns an error when the command line is invalid; see [`Self::parse_from`].
    pub fn parse() -> Result<Option<Self>> {
        let mut args = std::env::args_os();
        let command_name = args
            .next()
            .unwrap_or_else(|| OsString::from("m-parser-cli"));
        Self::parse_from(&command_name, args)
    }

    /// Parses arguments from any OS-string iterator.
    ///
    /// Keeping this separate from [`Self::parse`] makes parsing testable and
    /// avoids the panic that [`std::env::args`] raises for non-UTF-8 paths on
    /// Unix. Non-UTF-8 path arguments remain usable through [`OsString`].
    ///
    /// # Errors
    ///
    /// Returns an error for unknown options, missing or invalid option values, the wrong number
    /// of positional arguments, or a password that is not valid UTF-8.
    pub fn parse_from<I>(command_name: &OsStr, args: I) -> Result<Option<Self>>
    where
        I: IntoIterator<Item = OsString>,
    {
        let command_name = command_name.to_string_lossy();
        let mut args = args.into_iter();
        let mut format = FileFormat::default();
        let mut output_path = None;
        let mut filters = TransactionFilter::default();
        let mut positionals = Vec::new();
        let mut positional_only = false;

        while let Some(arg) = args.next() {
            let option = arg
                .to_str()
                .filter(|text| !positional_only && text.starts_with('-'));
            let Some(option) = option else {
                positionals.push(arg);
                continue;
            };

            // Only long options accept the `--flag=value` form.
            let (flag, inline) = match option.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => (flag, Some(value)),
                _ => (option, None),
            };
            let mut value = || match inline {
                Some(value) => Ok(OsString::from(value)),
                None => args
                    .next()
                    .with_context(|| format!("missing value for {flag}")),
            };

            match flag {
                "--" if inline.is_none() => positional_only = true,
                "-h" | "--help" if inline.is_none() => {
                    print_help(&command_name);
                    return Ok(None);
                }
                "-f" | "--format" => format = parse_format(&value()?)?,
                "-o" | "--output" => output_path = Some(PathBuf::from(value()?)),
                "--receipt-no" => filters
                    .receipt_nos
                    .push(text(flag, value()?)?.to_ascii_uppercase()),
                "--before" => {
                    filters.completion_time_before = Some(completion_time(flag, value()?)?)
                }
                "--after" => filters.completion_time_after = Some(completion_time(flag, value()?)?),
                "--details" => filters.details = Some(text(flag, value()?)?),
                "--status" => filters.status.push(parsed(flag, value()?)?),
                "--paid-in" => filters.paid_in = Some(parsed(flag, value()?)?),
                "--paid-out" => filters.paid_out = Some(parsed(flag, value()?)?),
                "--balance" => filters.balance = Some(parsed(flag, value()?)?),
                _ => bail!("unknown option: {option}"),
            }
        }

        let mut positionals = positionals.into_iter();
        let (Some(statement), password, None) =
            (positionals.next(), positionals.next(), positionals.next())
        else {
            bail!("{}", usage(&command_name));
        };

        Ok(Some(Self {
            format,
            output_path,
            statement_path: PathBuf::from(statement),
            password: password.map(|value| text("password", value)).transpose()?,
            filters,
        }))
    }
}

/// Converts the value of `name` to a UTF-8 string.
fn text(name: &str, value: OsString) -> Result<String> {
    value
        .into_string()
        .map_err(|_| anyhow::anyhow!("{name} must be valid UTF-8"))
}

/// Parses the value of `flag` into the type of the field receiving it.
fn parsed<T>(flag: &str, value: OsString) -> Result<T>
where
    T: for<'a> TryFrom<&'a str>,
{
    let value = text(flag, value)?;
    T::try_from(value.as_str())
        .ok()
        .with_context(|| format!("invalid value {value:?} for {flag}"))
}

/// Parses a `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS` value of `flag`.
fn completion_time(flag: &str, value: OsString) -> Result<TransactionCompletionTime> {
    let value = text(flag, value)?;
    // A date without a time means midnight at the start of that day.
    let full = if value.len() == 10 {
        format!("{value} 00:00:00")
    } else {
        value.clone()
    };
    TransactionCompletionTime::try_from(full.as_str()).with_context(|| {
        format!("invalid value {value:?} for {flag}; expected YYYY-MM-DD [HH:MM:SS]")
    })
}

fn parse_format(value: &OsStr) -> Result<FileFormat> {
    let value = value
        .to_str()
        .context("export format must be valid UTF-8")?;
    value.parse().with_context(|| {
        format!("invalid export format {value:?}; expected csv, markdown, md, html, json or xlsx")
    })
}

fn usage(command_name: &str) -> String {
    format!("usage: {command_name} [OPTIONS] [FILTERS] <statement.pdf> [password]")
}

fn print_help(command_name: &str) {
    let help = format!(
        concat!(
            "\n{} - export M-PESA statements\n\n",
            "{}\n\n",
            "OPTIONS:\n",
            "  -f, --format <format>    destination format: csv, markdown (md), html, json, xlsx\n",
            "                           [default: csv]\n",
            "  -o, --output <path>      output filename or existing directory\n",
            "  -h, --help               print this help\n\n",
            "FILTERS:\n",
            "  --receipt-no <no>        filter by receipt number (repeatable)\n",
            "  --before <time>          completed before (exclusive) YYYY-MM-DD [HH:MM:SS]\n",
            "  --after <time>           completed from (inclusive) YYYY-MM-DD [HH:MM:SS]\n",
            "  --details <text>         filter by details\n",
            "  --status <status>        filter by status (repeatable)\n",
            "  --paid-in <query>        filter by amount paid in\n",
            "  --paid-out <query>       filter by amount paid out\n",
            "  --balance <query>        filter by balance\n",
            "  <time> is YYYY-MM-DD or \"YYYY-MM-DD HH:MM:SS\"\n",
            "  <query> is N, =N, >N, >=N, <N, <=N or LO..HI (inclusive; commas and spaces allowed)\n",
            "  paid-out amounts are non-negative: a query's bounds lose their sign\n",
            "  use --paid-out 0 to keep only paid-in rows\n\n",
            "POSITIONAL:\n",
            "  <statement.pdf>          M-PESA statement PDF\n",
            "  [password]               statement password\n",
        ),
        command_name,
        usage(command_name)
    );
    let _ = std::io::stdout().lock().write_all(help.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use m_parser::{AmountFilter, Money};

    fn parse(args: &[&str]) -> Result<Option<Args>> {
        Args::parse_from(OsStr::new("mparser-cli"), args.iter().map(OsString::from))
    }

    fn money(text: &str) -> Money {
        Money::try_from(text).expect(text)
    }

    #[test]
    fn parses_defaults() {
        let args = parse(&["statement.pdf"]).unwrap().unwrap();
        assert_eq!(args.format, FileFormat::Csv);
        assert_eq!(args.statement_path, PathBuf::from("statement.pdf"));
        assert!(args.output_path.is_none());
        assert!(args.password.is_none());
    }

    #[test]
    fn rejects_unknown_options() {
        assert!(parse(&["--wat", "statement.pdf"]).is_err());
    }

    #[test]
    fn parses_amount_queries_in_filter_options() {
        let args = parse(&[
            "--paid-in",
            ">=1,000",
            "--paid-out",
            "50..300",
            "--balance",
            "-500",
            "statement.pdf",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(
            args.filters.paid_in,
            Some(AmountFilter::AtLeast(money("1000")))
        );
        assert_eq!(
            args.filters.paid_out,
            Some(AmountFilter::Between(money("50"), money("300")))
        );
        assert_eq!(
            args.filters.balance,
            Some(AmountFilter::Equal(money("-500")))
        );
    }

    #[test]
    fn rejects_unfinished_amount_queries() {
        assert!(parse(&["--paid-in", "500..", "statement.pdf"]).is_err());
    }

    #[test]
    fn collects_filters_in_both_forms() {
        let args = parse(&["--receipt-no", "A1", "--receipt-no=B2", "statement.pdf"])
            .unwrap()
            .unwrap();
        assert_eq!(args.filters.receipt_nos, ["A1", "B2"]);
    }

    #[test]
    fn treats_arguments_after_separator_as_positional() {
        let args = parse(&["--", "--odd.pdf"]).unwrap().unwrap();
        assert_eq!(args.statement_path, PathBuf::from("--odd.pdf"));
    }

    #[cfg(unix)]
    #[test]
    fn accepts_non_utf8_statement_paths() {
        use std::os::unix::ffi::OsStringExt;

        let path = OsString::from_vec(b"statement-\xff.pdf".to_vec());
        let args = Args::parse_from(OsStr::new("mparser-cli"), [path.clone()])
            .unwrap()
            .unwrap();
        assert_eq!(args.statement_path, PathBuf::from(path));
    }
}
