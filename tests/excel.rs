use std::{fs, io, path::Path};

use calamine::{Data, Reader, Xlsx, open_workbook};
use rust_xlsxwriter::{Format, Workbook};
use tempfile::tempdir;
use unshuffle_rows::{Blocker, Columns, excel::Sheet};

const FIELDS: Columns<'static> = Columns {
    key: "ID",
    anchor: "City",
    target: "Code",
};

fn input(path: &Path, reference: bool) -> Sheet {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    if reference {
        sheet.set_name("Before").unwrap();
        sheet.write_row(0, 0, ["Code", "City", "ID"]).unwrap();
        for (i, row) in [
            ["004", "D", "04"],
            ["003", "C", "03"],
            ["002", "B", "02"],
            ["=1+1", "A", "01"],
        ]
        .iter()
        .enumerate()
        {
            sheet.write_row(i as u32 + 1, 0, *row).unwrap();
        }
    } else {
        sheet.set_name("Today").unwrap();
        // An offset table exercises the source coordinates recorded in the log.
        sheet
            .write_row(
                2,
                1,
                ["ID", "City", "Code", "Paid", "Amount", "Date", "Note"],
            )
            .unwrap();
        for (i, row) in [
            ["01", "A", "002"],
            ["02", "B", "=1+1"],
            ["03", "C", "004"],
            ["04", "D", "003"],
        ]
        .iter()
        .enumerate()
        {
            sheet.write_row(i as u32 + 3, 1, *row).unwrap();
        }
        sheet.write_boolean(3, 4, true).unwrap();
        sheet.write_number(3, 5, 29.75).unwrap();
        sheet
            .write_number_with_format(3, 6, 45600.0, &Format::new().set_num_format("yyyy-mm-dd"))
            .unwrap();
        sheet.write_string(3, 7, "Entregado").unwrap();
    }
    book.save(path).unwrap();
    Sheet::open(path).unwrap()
}

#[test]
fn exports_only_approved_cells_with_a_complete_audit_and_preserves_types() {
    let dir = tempdir().unwrap();
    let current_path = dir.path().join("envíos.xlsx");
    let reference_path = dir.path().join("anterior.xlsx");
    let current = input(&current_path, false);
    let reference = input(&reference_path, true);
    let original = fs::read(&current_path).unwrap();
    let previous = fs::read(&reference_path).unwrap();

    let review = current.review(&reference, FIELDS).unwrap();
    assert_eq!(review.cycles().len(), 2);
    let output = dir.path().join("copia corregida.xlsx");
    review.export(&output, &[true, false]).unwrap();
    assert_eq!(fs::read(current_path).unwrap(), original);
    assert_eq!(fs::read(reference_path).unwrap(), previous);

    let mut book: Xlsx<_> = open_workbook(output).unwrap();
    assert_eq!(book.sheet_names(), ["Datos", "Registro de cambios"]);
    let data = book.worksheet_range("Datos").unwrap();
    assert_eq!(data[(1, 0)], "01");
    assert_eq!(data[(1, 2)], "=1+1");
    assert_eq!(data[(2, 2)], "002");
    assert_eq!(data[(3, 2)], "004");
    assert_eq!(data[(4, 2)], "003");
    assert_eq!(data[(1, 3)], Data::Bool(true));
    assert_eq!(data[(1, 4)], Data::Float(29.75));
    assert!(matches!(data[(1, 5)], Data::DateTime(d) if d.as_f64() == 45600.0));
    assert_eq!(data[(1, 6)], "Entregado");
    assert_eq!(data[(2, 6)], Data::Empty);

    let log = book.worksheet_range("Registro de cambios").unwrap();
    assert_eq!(log.get_size(), (5, 8));
    assert_eq!(log[(1, 1)], "01");
    assert_eq!(log[(1, 2)], "Code");
    assert_eq!(log[(1, 3)], "Today!D4");
    assert_eq!(log[(1, 4)], "002");
    assert_eq!(log[(1, 5)], "=1+1");
    assert_eq!(log[(1, 6)], "Before!A5");
    assert_eq!(log[(1, 7)], "Aplicado");
    assert_eq!(log[(4, 7)], "Omitido");
    for name in book.sheet_names() {
        assert!(book.worksheet_formula(&name).unwrap().is_empty());
    }
}

#[test]
fn existing_destinations_and_incomplete_decisions_leave_every_file_untouched() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("actual.xlsx");
    let current = input(&path, false);
    let reference = input(&dir.path().join("ref.xlsx"), true);
    let original = fs::read(&path).unwrap();
    let review = current.review(&reference, FIELDS).unwrap();
    assert_eq!(
        review.export(&path, &[true, true]).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(
        review
            .export(dir.path().join("copy.xlsx"), &[true])
            .unwrap_err()
            .kind(),
        io::ErrorKind::InvalidInput
    );
    assert!(
        review
            .export(dir.path().join("copy.csv"), &[false, false])
            .is_err()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn no_changes_produces_header_only_log() {
    let dir = tempdir().unwrap();
    let current = input(&dir.path().join("orders.xlsx"), false);
    let review = current.review(&current, FIELDS).unwrap();
    assert!(review.cycles().is_empty());
    let path = dir.path().join("copy.xlsx");
    review.export(&path, &[]).unwrap();
    let mut saved: Xlsx<_> = open_workbook(path).unwrap();
    assert_eq!(
        saved
            .worksheet_range("Registro de cambios")
            .unwrap()
            .height(),
        1
    );
}

#[test]
fn rejects_corrupt_books_formulas_merges_and_multiple_tabs() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("unsupported.xlsx");
    fs::write(&path, b"broken zip").unwrap();
    assert!(Sheet::open(&path).is_err());

    let mut formulas = Workbook::new();
    let sheet = formulas.add_worksheet();
    sheet.write_string(0, 0, "Value").unwrap();
    sheet.write_formula(1, 0, "=2+2").unwrap();
    formulas.save(&path).unwrap();
    assert!(Sheet::open(&path).unwrap_err().to_string().contains("A2"));

    let mut merged = Workbook::new();
    merged
        .add_worksheet()
        .merge_range(0, 0, 0, 1, "Title", &Format::new())
        .unwrap();
    merged.save(&path).unwrap();
    assert!(
        Sheet::open(&path)
            .unwrap_err()
            .to_string()
            .contains("combinadas")
    );
    merged.add_worksheet();
    merged.save(&path).unwrap();
    assert!(
        Sheet::open(&path)
            .unwrap_err()
            .to_string()
            .contains("una sola hoja")
    );
    assert!(Sheet::open(dir.path().join("macros.xlsm")).is_err());
}

#[test]
fn real_sheets_use_the_same_duplicate_and_missing_code_checks() {
    let dir = tempdir().unwrap();
    let reference = input(&dir.path().join("reference.xlsx"), true);
    let path = dir.path().join("current.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_row(0, 0, ["ID", "City", "Code"]).unwrap();
    sheet.write_row(1, 0, ["01", "A", "new"]).unwrap();
    sheet.write_row(2, 0, ["01", "B", "002"]).unwrap();
    sheet.write_row(3, 0, ["03", "C", "003"]).unwrap();
    sheet.write_row(4, 0, ["04", "D", "004"]).unwrap();
    book.save(&path).unwrap();
    let duplicate = Sheet::open(&path).unwrap();
    assert!(matches!(
        duplicate.review(&reference, FIELDS),
        Err(Blocker::DuplicateKey { .. })
    ));

    book.worksheet_from_index(0)
        .unwrap()
        .write_string(2, 0, "02")
        .unwrap();
    book.save(&path).unwrap();
    let updated = Sheet::open(&path).unwrap();
    let Err(Blocker::DifferentValues(differences)) = updated.review(&reference, FIELDS) else {
        panic!("expected the new and missing codes")
    };
    assert_eq!(differences[0].value, "=1+1");
    assert_eq!(differences[1].value, "new");
}

#[test]
fn rejects_numeric_codes_instead_of_guessing_missing_leading_zeroes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("numeric.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_row(0, 0, ["ID", "City", "Code"]).unwrap();
    sheet.write_row(1, 0, ["01", "A"]).unwrap();
    sheet.write_number(1, 2, 12).unwrap();
    book.save(&path).unwrap();
    let current = Sheet::open(path).unwrap();
    assert!(matches!(
        current.review(&current, FIELDS),
        Err(Blocker::IncompatibleType { .. })
    ));
}
