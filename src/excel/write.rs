use std::fs::File;

use calamine::{Data, Range};
use rust_xlsxwriter::{Format, FormatAlign, Workbook, Worksheet, XlsxError};

use super::{DATA, LOG};

pub(super) fn save(
    file: &mut File,
    data: &Range<Data>,
    log: &Range<Data>,
) -> Result<(), XlsxError> {
    let mut book = Workbook::new();
    let base = Format::new()
        .set_font_name("Helvetica Neue")
        .set_font_size(10)
        .set_align(FormatAlign::VerticalCenter);
    book.set_default_format(&base, 24, 64)?;
    write_table(book.add_worksheet(), DATA, data, &base)?;
    write_table(book.add_worksheet(), LOG, log, &base)?;
    book.save_to_writer(file)
}

fn write_table(
    sheet: &mut Worksheet,
    name: &str,
    cells: &Range<Data>,
    base: &Format,
) -> Result<(), XlsxError> {
    let header = base
        .clone()
        .set_bold()
        .set_background_color(0xDCEBE5)
        .set_font_color(0x104942)
        .set_align(FormatAlign::Center);
    let date = base.clone().set_num_format("yyyy-mm-dd");
    let timestamp = base.clone().set_num_format("yyyy-mm-dd hh:mm:ss");
    let time = base.clone().set_num_format("hh:mm:ss");
    let duration = base.clone().set_num_format("[h]:mm:ss");

    sheet
        .set_name(name)?
        .set_tab_color(if name == DATA { 0x104942 } else { 0xA13A18 });
    sheet.set_freeze_panes(1, 0)?;
    sheet.set_row_height(0, 24)?;
    for column in 0..cells.width() {
        sheet.set_column_width_pixels(column as u16, 108)?;
    }
    if cells.height() > 1 {
        sheet.autofilter(0, 0, cells.height() as u32 - 1, cells.width() as u16 - 1)?;
    }

    for (r, row) in cells.rows().enumerate() {
        let r = r as u32;
        for (c, value) in row.iter().enumerate() {
            let c = c as u16;
            match value {
                Data::String(text) => {
                    // Never interpret a user-supplied code as a formula or URL.
                    sheet.write_string_with_format(
                        r,
                        c,
                        text,
                        if r == 0 { &header } else { base },
                    )?;
                }
                Data::Float(n) => {
                    sheet.write_number_with_format(r, c, *n, base)?;
                }
                Data::Bool(b) => {
                    sheet.write_boolean_with_format(r, c, *b, base)?;
                }
                Data::DateTime(dt) => {
                    let n = dt.as_f64();
                    let format = if dt.is_duration() {
                        &duration
                    } else if n < 1.0 {
                        &time
                    } else if n.fract() == 0.0 {
                        &date
                    } else {
                        &timestamp
                    };
                    sheet.write_number_with_format(r, c, n, format)?;
                }
                Data::Empty => {}
                _ => unreachable!("unsupported values are rejected on import"),
            }
        }
    }
    sheet.set_autofit_max_width(420).autofit();
    Ok(())
}
