use std::fs;

use calamine::{Data, Reader, Xlsx, open_workbook};
use rust_xlsxwriter::Workbook;
use tempfile::tempdir;
use unshuffle_rows::{Blocker, SmartIssue, SmartRule, Table, analyze_smart, excel::Sheet};

const PRICE: SmartRule = SmartRule::UnitPrice {
    quantity: 0,
    total: 1,
};
const CODE: SmartRule = SmartRule::EmbeddedCode { text: 0 };
const EMAIL: SmartRule = SmartRule::NameEmail { name: 0 };
const EXAMPLE: &[u8] = include_bytes!("../examples/smart.csv");

fn table(csv: &str) -> Table {
    Table::read_csv(csv.as_bytes(), b';').unwrap()
}

fn blocked(csv: &str, rule: SmartRule, index: usize, reason: SmartIssue) {
    let input = table(csv);
    assert_eq!(
        analyze_smart(&input, input.headers.len() - 1, rule).unwrap_err(),
        Blocker::Indeterminate { index, reason },
        "{csv}"
    );
}

#[test]
fn all_three_rules_propose_only_complete_reversible_exchanges() {
    let input = Table::read_csv(EXAMPLE, b',').unwrap();
    for (target, rule, first) in [
        (2, PRICE, "800"),
        (4, SmartRule::EmbeddedCode { text: 3 }, "G-705"),
        (
            6,
            SmartRule::NameEmail { name: 5 },
            "maria.lopez@example.org",
        ),
    ] {
        let review = analyze_smart(&input, target, rule).unwrap();
        assert_eq!(review.cycles().len(), 2);
        assert_eq!(review.cycles()[0][0].reference_index, 1);
        assert_eq!(review.cycles()[0][0].after, first);
        assert_eq!(review.recover(|_| false), input);
        let first_only = review.recover(|group| group[0].current_index == 0);
        let mut expected = input.clone();
        expected.rows[0][target] = input.rows[1][target].clone();
        expected.rows[1][target] = input.rows[0][target].clone();
        assert_eq!(first_only, expected);
        let recovered = review.recover(|_| true);
        assert!(
            analyze_smart(&recovered, target, rule)
                .unwrap()
                .cycles()
                .is_empty()
        );
    }
}

#[test]
fn a_three_way_exchange_preserves_the_exact_price_text() {
    let input = table("Qty;Total;Price\n3;0,30;12.50\n2;1600;0,10\n4;50;800");
    let review = analyze_smart(&input, 2, PRICE).unwrap();
    let cycle = &review.cycles()[0];
    assert_eq!(
        cycle.iter().map(|c| c.current_index).collect::<Vec<_>>(),
        [0, 2, 1]
    );
    let output = review.recover(|_| true);
    assert_eq!(
        output,
        table("Qty;Total;Price\n3;0,30;0,10\n2;1600;800\n4;50;12.50")
    );
}

#[test]
fn prices_require_exact_totals_and_unambiguous_amounts() {
    let valid = table("Qty;Total;Price\n2;C$1,600;C$ 20\n0.5;C$10;C$800");
    assert_eq!(analyze_smart(&valid, 2, PRICE).unwrap().cycles().len(), 1);
    for row in [
        "0;0;1",
        "-1;10;10",
        "1;1,000;1",
        "1;10;C$1,0",
        "1;0.0000001;0",
        "$2;10;5",
        "2;C$10;$5",
        "1;9999999999999999999999999999999999999;1",
    ] {
        blocked(
            &format!("Q;T;P\n{row}"),
            PRICE,
            0,
            SmartIssue::InvalidAmount,
        );
    }
    blocked("Q;T;P\n3;1;0.333333", PRICE, 0, SmartIssue::NoMatch);
    blocked("Q;T;P\n1;1;1.00\n1;1;01", PRICE, 1, SmartIssue::Ambiguous);
}

#[test]
fn an_incomplete_or_non_bijective_rule_blocks_even_a_valid_subcycle() {
    blocked("Q;T;P\n1;2;1\n1;1;2\n1;4;3", PRICE, 2, SmartIssue::NoMatch);
    blocked("Q;T;P\n1;2;1\n1;2;2", PRICE, 0, SmartIssue::ConflictingRows);
    blocked(
        "Q;T;P\n1;2;1\n1;3;1\n1;1;2\n1;1;3",
        PRICE,
        1,
        SmartIssue::ConflictingRows,
    );
}

#[test]
fn matching_a_code_requires_a_whole_token_and_one_distinct_hit() {
    let input = table("Note;Code\nSee /G-101?x=9 (G-101);G-1\nRef G-1.;G-101");
    assert_eq!(
        analyze_smart(&input, 1, CODE)
            .unwrap()
            .recover(|_| true)
            .rows[0][1],
        "G-101"
    );
    blocked("Note;Code\nRef G-10;G-1", CODE, 0, SmartIssue::NoMatch);
    blocked(
        "Note;Code\nG-1 and G-2;G-2\nG-2;G-1",
        CODE,
        0,
        SmartIssue::Ambiguous,
    );
}

#[test]
fn name_matching_is_probable_and_rejects_collisions_or_unrelated_addresses() {
    assert!(EMAIL.is_probable());
    assert!(!CODE.is_probable() && !PRICE.is_probable());
    let input = table(
        "Name;Mail\nAndrés Peña;maria-lopez@example.org\nMaría López;ANDRES.PENA@example.org",
    );
    let output = analyze_smart(&input, 1, EMAIL).unwrap().recover(|_| true);
    assert_eq!(output.rows[0][1], "ANDRES.PENA@example.org");
    blocked(
        "Name;Mail\nAna;ana@a.org\nAna;ana@b.org",
        EMAIL,
        1,
        SmartIssue::Ambiguous,
    );
    blocked(
        "Name;Mail\nLuz Cruz;lcruz@example.org",
        EMAIL,
        0,
        SmartIssue::NoMatch,
    );
    blocked(
        "Name;Mail\nAna;ana@@example.org",
        EMAIL,
        0,
        SmartIssue::InvalidEmail,
    );
}

#[test]
fn bad_selections_or_missing_data_never_produce_an_exchange() {
    let input = table("Text;Code\nX;");
    assert_eq!(
        analyze_smart(&input, 0, CODE).unwrap_err(),
        Blocker::InvalidColumns
    );
    assert_eq!(
        analyze_smart(&input, 8, CODE).unwrap_err(),
        Blocker::InvalidColumns
    );
    assert!(matches!(
        analyze_smart(&input, 1, CODE),
        Err(Blocker::BlankCell { index: 0, .. })
    ));
    let duplicate = table("Text;Text\nX;X");
    assert!(matches!(
        analyze_smart(&duplicate, 1, CODE),
        Err(Blocker::InvalidHeader { .. })
    ));
}

#[test]
fn excel_keeps_prices_numeric_and_audits_original_source_coordinates() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("sales.xlsx");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("Sales").unwrap();
    sheet
        .write_row(2, 1, ["Qty", "Total", "Price", "Status"])
        .unwrap();
    sheet.write_row(3, 1, [2., 25., 20.]).unwrap();
    sheet.write_row(4, 1, [3., 60., 12.5]).unwrap();
    sheet.write_string(3, 4, "Paid").unwrap();
    workbook.save(&path).unwrap();
    let original = fs::read(&path).unwrap();
    let input = Sheet::open(&path).unwrap();
    let review = input.smart_review(2, PRICE).unwrap();
    let output = dir.path().join("recovered.xlsx");
    assert!(review.export(&path, &[true]).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(review.export(&output, &[]).is_err());
    review.export(&output, &[true]).unwrap();
    let mut copy: Xlsx<_> = open_workbook(output).unwrap();
    let data = copy.worksheet_range("Datos").unwrap();
    assert_eq!(data[(1, 2)], Data::Float(12.5));
    assert_eq!(data[(2, 2)], Data::Float(20.));
    assert_eq!(data[(1, 3)], "Paid");
    let log = copy.worksheet_range("Registro de cambios").unwrap();
    assert_eq!(log[(1, 3)], "Sales!D4");
    assert_eq!(log[(1, 6)], "Sales!D5");
    assert_eq!(log[(1, 7)], "Aplicado");
    assert_eq!(log[(1, 8)], "Cantidad × precio = total");
    assert_eq!(log[(1, 9)], "Sales!B4 × Sales!D5 = Sales!C4");
    assert_eq!(log[(1, 10)], "Verificada por regla");
}

#[test]
fn csv_audit_marks_name_matches_as_probable_even_when_skipped() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("emails.xlsx");
    let input = Sheet::read_csv(EXAMPLE, b',').unwrap();
    let review = input
        .smart_review(6, SmartRule::NameEmail { name: 5 })
        .unwrap();
    review.export(&path, &[true, false]).unwrap();
    let mut copy: Xlsx<_> = open_workbook(path).unwrap();
    let data = copy.worksheet_range("Datos").unwrap();
    assert_eq!(data[(1, 6)], "maria.lopez@example.org");
    assert_eq!(data[(4, 6)], "sofia.rivas@example.org");
    let log = copy.worksheet_range("Registro de cambios").unwrap();
    assert_eq!(log[(3, 7)], "Omitido");
    assert_eq!(log[(3, 10)], "Probable");
}
