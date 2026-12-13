use std::{fs, path::Path};

use m_parser::Statement;

#[test]
fn parses_local_statement_pdfs() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/statements");
    let entries = fs::read_dir(&fixture_dir)
        .unwrap_or_else(|error| panic!("could not read statements directory: {error}"));
    let pdfs: Vec<_> = entries
        .map(|entry| entry.expect("could not read statement entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("pdf"))
        })
        .collect();

    for path in pdfs {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file =
            fs::File::open(&path).unwrap_or_else(|_| panic!("could not open statement {name}"));
        let password_path = path.with_extension("password");
        let password = match fs::read_to_string(password_path) {
            Ok(password) => Some(password.trim_end_matches(['\r', '\n']).to_owned()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                panic!("could not read password for {name}: {error}")
            }
        };
        let statement = Statement::new(file, password.as_deref())
            .unwrap_or_else(|e| panic!("could not parse statement {name}: {e}"));

        assert!(
            !statement.details().customer_name().is_empty(),
            "{name} has an empty customer name"
        );
        let period = &statement.details().statement_period();
        assert!(
            period.start_date() <= period.end_date(),
            "{name} has a reversed statement period"
        );
        for transaction in statement.transactions() {
            assert_eq!(
                transaction.receipt_no().len(),
                10,
                "{name} has a malformed receipt number"
            );
        }
    }
}
