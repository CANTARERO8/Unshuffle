use crate::design::*;
use crate::session::{Method, Session};
use eframe::egui::{self, *};
use unshuffle_rows::SmartRule;

const MAX_ROUTES: usize = 8;

pub fn show(ui: &mut Ui, session: &mut Session, lang: Language, height: f32) -> bool {
    let es = lang == Language::Es;
    let count = session.changed;
    let rule = session.inputs.rule();
    let compact = height < 755.;
    ui.add_space(if compact { 10. } else { 18. });
    if count == 0 {
        title(
            ui,
            if rule.is_some() {
                "Smart "
            } else {
                lang.t("Los datos ", "The records ")
            },
            if rule.is_some() {
                "Recovery"
            } else {
                lang.t("coinciden", "match")
            },
        );
        body(
            ui,
            if rule.is_some() {
                lang.t(
                    "Todos los valores cumplen la regla elegida. No hay cambios que proponer.",
                    "All values already match the selected rule. No changes to propose.",
                )
            } else {
                lang.t(
                    "Cada código sigue asociado a la misma clave. No hay cambios que aprobar.",
                    "Every code is still linked to its original key. No changes need approval.",
                )
            },
            MUTED,
        );
        return false;
    }

    let intro = strip(ui, if compact { 84. } else { 92. });
    let primary = lang.t(
        if session.example {
            "guías "
        } else {
            "códigos "
        },
        if session.example {
            "tracking codes "
        } else {
            "codes "
        },
    );
    let mut heading = ui.new_child(UiBuilder::new().max_rect(left(intro, intro.width() - 202.)));
    if let Some(rule) = rule {
        let heading_text = if es {
            format!("{count} cambios ")
        } else {
            format!("{count} changes ")
        };
        let status = if rule.is_probable() {
            lang.t("probables", "to verify")
        } else {
            lang.t("según la regla", "to review")
        };
        title(&mut heading, &heading_text, status);
    } else {
        title(
            &mut heading,
            &format!("{count} {primary}"),
            lang.t("fuera de lugar", "out of place"),
        );
    }
    let subtitle = if let Some(rule) = rule {
        let fields = session.inputs.current.sheet.headers();
        let target = &fields[session.inputs.target];
        let relation = match rule {
            SmartRule::UnitPrice { quantity, total } => {
                format!("{} × {target} = {}", fields[quantity], fields[total])
            }
            SmartRule::EmbeddedCode { text } => {
                if es {
                    format!("Busca {target} como código completo en {}.", fields[text])
                } else {
                    format!("Find the full {target} code in {}.", fields[text])
                }
            }
            SmartRule::NameEmail { .. } => lang
                .t(
                    "Comprueba cada identidad antes de aprobar.",
                    "Confirm each identity before approving.",
                )
                .into(),
        };
        format!("Smart Recovery    {relation}")
    } else if session.example {
        lang.t(
            "Ejemplo con seis pedidos. Elige una fila para seguir su guía.",
            "Six sample orders. Select a row to trace its tracking code.",
        )
        .to_owned()
    } else if es {
        format!(
            "{} registros comparados por {}. Solo se revisará la columna {}.",
            session.inputs.current.sheet.rows().len(),
            session.inputs.names()[0],
            session.inputs.names()[2]
        )
    } else {
        format!(
            "{} records matched by {}. Only {} will be reviewed.",
            session.inputs.current.sheet.rows().len(),
            session.inputs.names()[0],
            session.inputs.names()[2]
        )
    };
    label(
        ui,
        left(intro, intro.width() - 200.).with_min_y(intro.bottom() - 28.),
        &subtitle,
        FontId::proportional(16.),
        MUTED,
        Align2::LEFT_CENTER,
    );
    let toggle = if session.preview {
        lang.t("Ver original", "View original")
    } else {
        lang.t("Ver corrección", "Preview correction")
    };
    if button(ui, right(intro, 180.), toggle, Action::Quiet) {
        session.preview = !session.preview;
    }
    ui.add_space(if compact { 10. } else { 18. });

    let rows = session.routes.len();
    let mut reserve = if compact { 420. } else { 473. };
    if session.decisions.iter().all(Option::is_some) {
        reserve += 24.;
    }
    let h = ((height - reserve) / rows.min(MAX_ROUTES) as f32).clamp(34., 65.);
    let key_move = ui.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp)));
    if key_move.0 {
        session.selected = (session.selected + 1).min(rows - 1);
    }
    if key_move.1 {
        session.selected = session.selected.saturating_sub(1);
    }
    if rows <= MAX_ROUTES {
        diagram(ui, session, lang, h);
    } else {
        long_cycle(ui, session, lang, h, key_move.0 || key_move.1);
    }
    let divider = strip(ui, 1.);
    line(ui, divider.left_center(), divider.right_center(), INK, 1.);

    ui.add_space(if compact { 10. } else { 14. });
    details(ui, session, lang);
    ui.add_space(if compact { 12. } else { 20. });
    decisions(ui, session, lang)
}

fn cells(ui: &Ui, rect: Rect, fields: [&str; 3], reverse: bool, header: bool, changed: bool) {
    let inner = rect.shrink2(vec2(11., 0.));
    let w = inner.width();
    let edge = w * 0.27;
    let code = w * 0.35;
    let gap = 7.;
    let middle = if reverse {
        inner
            .with_min_x(inner.left() + code + gap)
            .with_max_x(inner.right() - edge - gap)
    } else {
        inner
            .with_min_x(inner.left() + edge + gap)
            .with_max_x(inner.right() - code - gap)
    };
    let rects = if reverse {
        [right(inner, edge), middle, left(inner, code)]
    } else {
        [left(inner, edge), middle, right(inner, code)]
    };
    for (i, (&text, rect)) in fields.iter().zip(rects).enumerate() {
        let align = match (reverse, i) {
            (true, 0) | (false, 2) => Align2::RIGHT_CENTER,
            (true, 1) => Align2::CENTER_CENTER,
            _ => Align2::LEFT_CENTER,
        };
        let font = if header {
            medium(14.5)
        } else if i == 1 {
            FontId::proportional(17.)
        } else {
            FontId::monospace(if w < 305. { 14. } else { 16. })
        };
        let ink = if header {
            MUTED
        } else if changed && i == 2 {
            RUST
        } else {
            INK
        };
        label(ui, rect, text, font, ink, align);
    }
}

fn diagram(ui: &mut Ui, s: &mut Session, lang: Language, row_h: f32) {
    let bar = strip(ui, 40.);
    let w = bar.width() * if bar.width() > 960. { 0.34 } else { 0.37 };
    let a = left(bar, w);
    let b = right(bar, w);
    let current = if s.preview {
        lang.t("Vista previa", "Preview")
    } else {
        lang.t("Archivo actual", "Current file")
    };
    let (reference, origin) = match &s.inputs.method {
        Method::Reference { book, .. } => (lang.t("Referencia", "Reference"), book.label.as_str()),
        Method::Smart(rule) => (
            lang.t("Propuesta", "Proposal"),
            if rule.is_probable() {
                lang.t("Probable", "Probable")
            } else {
                lang.t("Verificada por regla", "Matches rule")
            },
        ),
    };
    let left_title = ui.painter().text(
        a.left_center(),
        Align2::LEFT_CENTER,
        current,
        medium(18.),
        INK,
    );
    let right_title = ui.painter().text(
        b.right_center(),
        Align2::RIGHT_CENTER,
        reference,
        medium(18.),
        INK,
    );
    label(
        ui,
        a.with_min_x(left_title.right() + 10.),
        &s.inputs.current.label,
        FontId::proportional(15.),
        MUTED,
        Align2::LEFT_CENTER,
    );
    label(
        ui,
        b.with_max_x(right_title.left() - 10.),
        origin,
        FontId::proportional(15.),
        MUTED,
        Align2::RIGHT_CENTER,
    );
    let center = bar.with_min_x(a.right() + 10.).with_max_x(b.left() - 10.);
    let hint = if s.preview {
        lang.t("Valores propuestos", "Proposed values")
    } else {
        lang.t("Recorrido actual", "Current assignments")
    };
    label(ui, center, hint, medium(14.5), MUTED, Align2::CENTER_CENTER);
    for r in [a, b] {
        line(ui, r.left_bottom(), r.right_bottom(), INK, 1.);
    }
    let header = strip(ui, 35.);
    let headings = if s.inputs.rule().is_some() {
        let [_, evidence, target] = s.inputs.names();
        [lang.t("Registro", "Record"), evidence, target]
    } else if s.example && lang == Language::En {
        ["Order", "City", "Code"]
    } else {
        s.inputs.names()
    };
    cells(ui, left(header, w), headings, false, true, false);
    cells(ui, right(header, w), headings, true, true, false);
    let graph = strip(ui, row_h * s.routes.len() as f32);
    let row = |i: usize| {
        Rect::from_min_size(
            graph.min + vec2(0., row_h * i as f32),
            vec2(graph.width(), row_h),
        )
    };
    let destination = |i: usize| {
        if s.preview {
            i
        } else {
            s.routes[i].destination
        }
    };

    for i in 0..s.routes.len() {
        let [key, anchor, before] = s.record(i);
        let text = format!("{key}   {anchor}   {before} → {}", s.expected(i));
        let select = control(ui, left(row(i), w), ("source", i), &text);
        let target = format!(
            "{}   {}",
            s.record(destination(i))[0],
            s.expected(destination(i))
        );
        let to = control(ui, right(row(destination(i)), w), ("target", i), &target);
        let clicked =
            select.clicked() || select.gained_focus() || to.clicked() || to.gained_focus();
        select.on_hover_text(text);
        to.on_hover_text(target);
        if clicked {
            s.selected = i;
        }
    }
    let t =
        ui.ctx()
            .animate_bool_with_time(ui.scope_id().with(("preview", s.group)), s.preview, 0.27);
    for i in (0..s.routes.len())
        .filter(|&i| i != s.selected)
        .chain(std::iter::once(s.selected))
    {
        let active = i == s.selected;
        let changed = s.routes[i].destination != i && !s.preview;
        let p = left(row(i), w).right_center();
        let q = right(row(s.routes[i].destination), w)
            .left_center()
            .lerp(right(row(i), w).left_center(), t);
        let dx = vec2((q.x - p.x) * 0.43, 0.);
        let color = match (active, changed) {
            (true, true) => RUST,
            (true, false) => TEAL,
            (false, true) => Color32::from_rgb(200, 101, 64),
            (false, false) => Color32::from_rgb(141, 173, 161),
        };
        let width = if active {
            3.6
        } else if changed {
            2.3
        } else {
            1.5
        };
        for stroke in [Stroke::new(width + 3., PAPER), Stroke::new(width, color)] {
            ui.painter()
                .add(egui::epaint::CubicBezierShape::from_points_stroke(
                    [p, p + dx, q - dx, q],
                    false,
                    Color32::TRANSPARENT,
                    stroke,
                ));
        }
    }
    for i in 0..s.routes.len() {
        let changed = s.routes[i].destination != i && !s.preview;
        let bg = if changed { PEACH } else { MINT };
        let l = left(row(i), w);
        let r = right(row(i), w);
        if i == s.selected {
            ui.painter().rect_filled(l, 0, bg);
        }
        if i == destination(s.selected) {
            ui.painter().rect_filled(r, 0, bg);
        }
        for rect in [l, r] {
            line(ui, rect.left_top(), rect.right_top(), RULE, 1.);
        }
        let [key, anchor, before] = s.record(i);
        let after = s.expected(i);
        cells(
            ui,
            l,
            [key, anchor, if s.preview { after } else { before }],
            false,
            false,
            changed,
        );
        cells(ui, r, [key, anchor, after], true, false, changed);
    }
}

fn long_cycle(ui: &mut Ui, s: &mut Session, lang: Language, row_h: f32, scroll: bool) {
    let header = strip(ui, 38.);
    let before = lang.t("Valor actual", "Current value");
    let after = lang.t("Propuesta", "Proposed value");
    let mut names = s.inputs.names();
    if s.inputs.rule().is_some() {
        names[0] = lang.t("Registro", "Record");
    }
    let col = |r: Rect, i: usize| {
        let w = (r.width() - 20.) * 0.25;
        Rect::from_min_size(r.min + vec2(w * i as f32, 0.), vec2(w - 8., r.height()))
    };
    for (i, str) in [names[0], names[1], before, after].into_iter().enumerate() {
        label(
            ui,
            col(header, i),
            str,
            medium(16.),
            MUTED,
            Align2::LEFT_CENTER,
        );
    }
    let mut area = ScrollArea::vertical()
        .id_salt(("rows", s.group))
        .auto_shrink([false, true])
        .max_height(row_h * 6.);
    if scroll {
        area = area.vertical_scroll_offset(row_h * s.selected.saturating_sub(2) as f32);
    }
    area.show_rows(ui, row_h, s.routes.len(), |ui, indices| {
        for i in indices {
            let rect = strip(ui, row_h);
            let [key, anchor, code] = s.record(i);
            let fields = [key, anchor, code, s.expected(i)];
            let full = fields.join("   ");
            let response = control(ui, rect, ("long", i), &full).on_hover_text(full);
            if i == s.selected {
                ui.painter()
                    .rect_filled(rect, 0, if s.preview { MINT } else { PEACH });
            }
            line(ui, rect.left_top(), rect.right_top(), RULE, 1.);
            for (j, field) in fields.iter().enumerate() {
                label(
                    ui,
                    col(rect, j),
                    field,
                    if j == if s.preview { 3 } else { 2 } {
                        medium(17.)
                    } else {
                        FontId::proportional(17.)
                    },
                    if j == 3 { TEAL } else { INK },
                    Align2::LEFT_CENTER,
                );
            }
            if response.clicked() || response.gained_focus() {
                s.selected = i;
            }
        }
    });
}

fn details(ui: &mut Ui, s: &Session, lang: Language) {
    let i = s.selected;
    let [key, anchor, before] = s.record(i);
    let to = s.record(s.routes[i].destination)[0];
    let expected = s.expected(i);
    let key_name = s.inputs.names()[0];
    let (explanation, detail) = if let Some(rule) = s.inputs.rule() {
        let row = &s.inputs.current.sheet.rows()[s.routes[i].row];
        let evidence = match rule {
            SmartRule::UnitPrice { quantity, .. } => {
                format!("{} × {expected} = {anchor}", row[quantity])
            }
            SmartRule::EmbeddedCode { .. } => {
                if lang == Language::Es {
                    format!("«{anchor}» contiene {expected}")
                } else {
                    format!("“{anchor}” contains {expected}")
                }
            }
            SmartRule::NameEmail { .. } => {
                if lang == Language::Es {
                    format!("Correo probable para {anchor} — {expected}")
                } else {
                    format!("Probable email for {anchor} — {expected}")
                }
            }
        };
        let text = if before == expected {
            lang.t(
                "Este valor ya cumple la regla.",
                "This value already matches the rule.",
            )
            .to_owned()
        } else {
            let source = s.record(s.routes[i].source)[0];
            if lang == Language::Es {
                format!(
                    "El registro {key} pasaría de {before} a {expected}, procedente del registro {source}."
                )
            } else {
                format!(
                    "Record {key} currently has {before}. The proposed value {expected} comes from record {source}."
                )
            }
        };
        (evidence, text)
    } else if before == expected {
        (
            format!("{key}   {anchor}"),
            lang.t(
                "Este valor ya coincide con la referencia. No cambiará.",
                "This value already matches the reference and will stay unchanged.",
            )
            .to_owned(),
        )
    } else if lang == Language::Es {
        (
            if s.preview {
                format!("{key_name} {key} recibiría {expected}")
            } else {
                format!("En la referencia, {before} figura en {to}")
            },
            format!("{key_name} {key} ({anchor}) pasaría de {before} a {expected}."),
        )
    } else {
        let k = if s.example { "Order" } else { key_name };
        (
            if s.preview {
                format!("{k} {key} would receive {expected}")
            } else {
                format!("The reference places {before} on {to}")
            },
            format!("{k} {key} ({anchor}) would change from {before} to {expected}."),
        )
    };
    ui.add(egui::Label::new(RichText::new(explanation).font(book(23.)).color(INK)).wrap());
    ui.add_space(3.);
    body(ui, &detail, MUTED);
}

fn decisions(ui: &mut Ui, s: &mut Session, lang: Language) -> bool {
    let es = lang == Language::Es;
    let total = s.decisions.len();
    let n = s.group + 1;
    let status = match s.decisions[s.group] {
        Some(true) => lang.t("Aprobado", "Approved"),
        Some(false) => lang.t("Omitido", "Skipped"),
        None => lang.t("Sin decidir", "Undecided"),
    };
    let row = strip(ui, 68.);
    line(ui, row.left_top(), row.right_top(), RULE, 1.);
    let group = if es {
        format!("Intercambio {n} de {total}")
    } else {
        format!("Exchange {n} of {total}")
    };
    let start_x = if total > 1 {
        let buttons = left(row, 88.);
        if s.group > 0 && button(ui, left(buttons, 38.), "←", Action::Quiet) {
            s.show_group(s.group - 1);
        }
        if n < total && button(ui, right(buttons, 38.), "→", Action::Quiet) {
            s.show_group(s.group + 1);
        }
        buttons.right() + 16.
    } else {
        row.left()
    };
    let label_title = ui.painter().text(
        pos2(start_x, row.center().y),
        Align2::LEFT_CENTER,
        group,
        medium(17.),
        INK,
    );
    if row.width() > 825. || total == 1 {
        ui.painter().text(
            label_title.right_center() + vec2(14., 0.),
            Align2::LEFT_CENTER,
            status,
            FontId::proportional(16.),
            MUTED,
        );
    }
    if s.decisions.iter().all(Option::is_some) {
        let change = lang.t("Cambiar decisión", "Change decision");
        if button(ui, left(right(row, 360.), 150.), change, Action::Link) {
            s.decisions[s.group] = None;
            s.preview = false;
        }
        if button(
            ui,
            right(row, 195.),
            lang.t("Guardar copia…", "Save a copy…"),
            Action::Main,
        ) {
            return true;
        }
        let count = s.accepted_count();
        let summary = if es {
            format!(
                "{count} celdas aprobadas para la copia. El registro incluye todas las decisiones."
            )
        } else {
            format!("{count} approved cells in the copy. The log includes every decision.")
        };
        body(ui, &summary, MUTED);
    } else {
        if button(
            ui,
            left(right(row, 306.), 100.),
            lang.t("Omitir", "Skip"),
            Action::Link,
        ) {
            s.decide(false);
        }
        if button(
            ui,
            right(row, 198.),
            lang.t("Aprobar intercambio", "Approve exchange"),
            Action::Main,
        ) {
            s.decide(true);
        }
    }
    false
}
