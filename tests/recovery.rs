use unshuffle_rows::{Blocker, Columns, CountDifference, Input, Table, analyze};

const COLUMNS: Columns<'static> = Columns {
    key: "Pedido",
    anchor: "Destino",
    target: "Guía",
};

fn csv(text: &str) -> Table {
    Table::read_csv(text.as_bytes(), b',').unwrap()
}

fn shipments() -> (Table, Table) {
    (
        csv(include_str!("../examples/current.csv")),
        csv(include_str!("../examples/reference.csv")),
    )
}

#[test]
fn restores_the_four_shipments_once_without_rolling_back_the_delivery() {
    let (current, reference) = shipments();
    let review = analyze(&current, &reference, COLUMNS).unwrap();
    let [cycle] = review.cycles() else {
        panic!("expected one cycle")
    };
    let route: Vec<_> = cycle.iter().map(|c| (c.key, c.before, c.after)).collect();
    assert_eq!(
        route,
        [
            ("0431", "G-701", "G-705"),
            ("0432", "G-702", "G-701"),
            ("0434", "G-704", "G-702"),
            ("0435", "G-705", "G-704"),
        ]
    );

    let recovered = review.recover(|_| true);
    let mut expected = reference.clone();
    expected.rows[0][3] = "Entregado".into();
    assert_eq!(recovered, expected);
    assert_eq!(
        analyze(&recovered, &reference, COLUMNS)
            .unwrap()
            .cycles()
            .len(),
        0
    );
    assert_eq!((current, reference), shipments());
}

#[test]
fn every_permutation_of_the_six_guides_yields_closed_reversible_cycles() {
    let (_, reference) = shipments();
    let permutations = (1..=reference.rows.len()).product::<usize>();
    for mut n in 0..permutations {
        let mut current = reference.clone();
        let mut guides: Vec<_> = reference.rows.iter().map(|row| row[2].clone()).collect();
        // Choose one of the remaining guides at each step, without replacement.
        for row in &mut current.rows {
            let choices = guides.len();
            row[2] = guides.swap_remove(n % choices);
            n /= choices;
        }
        let review = analyze(&current, &reference, COLUMNS).unwrap();
        for cycle in review.cycles() {
            assert!(cycle.len() >= 2);
            for (i, change) in cycle.iter().enumerate() {
                assert_eq!(change.before, cycle[(i + 1) % cycle.len()].after);
            }
        }
        assert_eq!(review.recover(|_| true), reference);
    }
}

#[test]
fn whole_rows_can_move_and_headers_can_change_position() {
    let (mut current, mut reference) = shipments();
    reference.headers.swap(0, 2);
    for row in &mut reference.rows {
        row.swap(0, 2);
    }
    reference.rows.reverse();
    current.rows.rotate_left(1);
    let review = analyze(&current, &reference, COLUMNS).unwrap();
    let first = &review.cycles()[0][0];
    assert_eq!(
        (first.key, first.current_index, first.reference_index),
        ("0432", 0, 4)
    );
    let recovered = review.recover(|_| true);
    assert_eq!(recovered.rows[5], ["0431", "Estelí", "G-705", "Entregado"]);
    let aligned = analyze(&recovered, &reference, COLUMNS).unwrap();
    assert!(aligned.cycles().is_empty());
    assert_eq!(aligned.recover(|_| panic!("no decision needed")), recovered);
}

#[test]
fn accepts_or_skips_each_complete_cycle_independently() {
    let (_, reference) = shipments();
    let mut current = reference.clone();
    for (a, b) in [(0, 2), (1, 3), (3, 5)] {
        let (left, right) = current.rows.split_at_mut(b);
        std::mem::swap(&mut left[a][2], &mut right[0][2]);
    }
    let review = analyze(&current, &reference, COLUMNS).unwrap();
    assert_eq!(review.cycles().len(), 2);
    assert_eq!(review.recover(|_| false), current);
    let recovered = review.recover(|cycle| cycle[0].key == "0432");
    for i in 0..6 {
        let expected = if [1, 3, 5].contains(&i) {
            &reference
        } else {
            &current
        };
        assert_eq!(recovered.rows[i], expected.rows[i]);
    }
    let pending = analyze(&recovered, &reference, COLUMNS).unwrap();
    assert_eq!(pending.cycles().len(), 1);
    assert_eq!(pending.cycles()[0].len(), 2);
}

#[test]
fn reports_both_the_new_and_the_missing_guide() {
    let (mut current, reference) = shipments();
    current.rows[0][2] = "G-809".into();
    assert_eq!(
        analyze(&current, &reference, COLUMNS).unwrap_err(),
        Blocker::DifferentValues(vec![
            CountDifference {
                value: "G-701".into(),
                current: 0,
                reference: 1
            },
            CountDifference {
                value: "G-809".into(),
                current: 1,
                reference: 0
            },
        ])
    );
}

#[test]
fn compares_frequencies_even_when_the_set_of_values_is_identical() {
    let now = csv("Pedido,Destino,Guía\nA,X,1\nB,Y,1\nC,Z,2");
    let old = csv("Pedido,Destino,Guía\nA,X,2\nB,Y,1\nC,Z,2");
    let Blocker::DifferentValues(differences) = analyze(&now, &old, COLUMNS).unwrap_err() else {
        panic!("expected changed frequencies")
    };
    assert_eq!(differences.len(), 2);
    assert_eq!((differences[0].current, differences[0].reference), (2, 1));
}

#[test]
fn repeated_guides_are_safe_only_if_they_stay_with_the_same_keys() {
    let (mut current, mut reference) = shipments();
    current.rows[5][2] = "G-703".into();
    reference.rows[5][2] = "G-703".into();
    assert_eq!(
        analyze(&current, &reference, COLUMNS).unwrap().cycles()[0].len(),
        4
    );
    current.rows[2][2] = "G-701".into();
    current.rows[0][2] = "G-703".into();
    assert_eq!(
        analyze(&current, &reference, COLUMNS).unwrap_err(),
        Blocker::AmbiguousValue("G-703".into())
    );
}

#[test]
fn duplicate_identifiers_block_either_input() {
    let (mut current, reference) = shipments();
    current.rows[1][0] = "0431".into();
    for (left, right, input) in [
        (&current, &reference, Input::Current),
        (&reference, &current, Input::Reference),
    ] {
        assert_eq!(
            analyze(left, right, COLUMNS).unwrap_err(),
            Blocker::DuplicateKey {
                input,
                key: "0431".into(),
                first: 0,
                index: 1
            }
        );
    }
}

#[test]
fn zeroes_and_whitespace_in_identifiers_are_significant() {
    let (mut current, reference) = shipments();
    current.rows[0][0] = "431".into();
    current.rows[1][0] = "0432 ".into();
    assert_eq!(
        analyze(&current, &reference, COLUMNS).unwrap_err(),
        Blocker::DifferentKeys {
            only_current: vec!["431".into(), "0432 ".into()],
            only_reference: vec!["0431".into(), "0432".into()],
        }
    );
}

#[test]
fn checks_the_independent_anchor_before_suggesting_a_repair() {
    let (mut current, reference) = shipments();
    current.rows[0][1] = "León".into();
    assert_eq!(
        analyze(&current, &reference, COLUMNS).unwrap_err(),
        Blocker::AnchorMismatch {
            key: "0431".into(),
            current: "León".into(),
            reference: "Estelí".into()
        }
    );
}

#[test]
fn blank_required_cells_empty_tables_and_truncated_rows_are_blocked() {
    let (current, reference) = shipments();
    for col in 0..3 {
        let mut invalid = current.clone();
        invalid.rows[3][col] = " \t".into();
        assert_eq!(
            analyze(&invalid, &reference, COLUMNS).unwrap_err(),
            Blocker::BlankCell {
                input: Input::Current,
                index: 3,
                column: current.headers[col].clone()
            }
        );
    }
    let mut invalid = reference.clone();
    invalid.rows[0].pop();
    assert_eq!(
        analyze(&current, &invalid, COLUMNS).unwrap_err(),
        Blocker::InvalidWidth {
            input: Input::Reference,
            index: 0
        }
    );
    invalid.rows.clear();
    assert_eq!(
        analyze(&current, &invalid, COLUMNS).unwrap_err(),
        Blocker::EmptyTable(Input::Reference)
    );
}

#[test]
fn selected_headers_must_be_present_distinct_and_unambiguous() {
    let (mut current, reference) = shipments();
    let overlap = Columns {
        anchor: COLUMNS.key,
        ..COLUMNS
    };
    assert_eq!(
        analyze(&current, &reference, overlap).unwrap_err(),
        Blocker::InvalidColumns
    );
    current.headers[3] = "Guía".into();
    assert!(matches!(
        analyze(&current, &reference, COLUMNS),
        Err(Blocker::InvalidHeader { .. })
    ));
    current.headers[3] = "Estado".into();
    current.headers[2] = "Guia".into();
    assert!(matches!(
        analyze(&current, &reference, COLUMNS),
        Err(Blocker::InvalidHeader { .. })
    ));
}

#[test]
fn csv_handles_bom_crlf_quotes_and_preserves_other_fields_exactly() {
    let text = "\u{feff}Pedido;Destino;Guía;Nota\r\n01;\"A;B\";002;\"texto\r\ncitado\"\r\n02;León;001;=1+1\r\n";
    let current = Table::read_csv(text.as_bytes(), b';').unwrap();
    let reference = csv("Pedido,Destino,Guía\n01,A;B,001\n02,León,002");
    let result = analyze(&current, &reference, COLUMNS)
        .unwrap()
        .recover(|_| true);
    assert_eq!(result.rows[0], ["01", "A;B", "001", "texto\r\ncitado"]);
    assert_eq!(result.rows[1], ["02", "León", "002", "=1+1"]);
    assert!(Table::read_csv(&b"a,b\n1,\xff"[..], b',').is_err());
    assert!(Table::read_csv(&b"a,b\n1"[..], b',').is_err());
}
