//! Test the desktop workflow with real XLSX files before connecting the UI.
use std::io::{self, Write};
use std::process::ExitCode;

use unshuffle_rows::{Blocker, Columns, Input, excel::Sheet};

fn ask(prompt: &str) -> io::Result<String> {
    print!("{prompt} ");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Revisión cancelada.",
        ));
    }
    Ok(line.trim().to_owned())
}

fn explain(error: Blocker) -> io::Error {
    let source = |input| match input {
        Input::Current => "actual",
        Input::Reference => "de referencia",
    };
    let message = match error {
        Blocker::EmptyTable(input) => format!("La hoja {} no tiene datos.", source(input)),
        Blocker::InvalidColumns => "Elige tres columnas distintas.".into(),
        Blocker::InvalidHeader { input, name } => format!(
            "Falta o se repite el encabezado {name:?} en la hoja {}.",
            source(input)
        ),
        Blocker::InvalidWidth { .. } => "Las filas no tienen el mismo ancho.".into(),
        Blocker::BlankCell {
            input,
            index,
            column,
        } => format!(
            "La columna {column:?} está vacía en el registro {} de la hoja {}.",
            index + 1,
            source(input)
        ),
        Blocker::IncompatibleType {
            input,
            index,
            column,
        } => format!(
            "Tipo incompatible en {column:?}, registro {} de la hoja {}. Usa códigos de texto y tipos consistentes.",
            index + 1,
            source(input)
        ),
        Blocker::DuplicateKey { input, key, .. } => {
            format!("La clave {key:?} se repite en la hoja {}.", source(input))
        }
        Blocker::DifferentKeys {
            only_current,
            only_reference,
        } => format!(
            "Claves solo en el archivo actual {only_current:?}. Solo en la referencia {only_reference:?}."
        ),
        Blocker::AnchorMismatch {
            key,
            current,
            reference,
        } => format!(
            "La clave {key:?} cambió de {reference:?} a {current:?} en la columna de control."
        ),
        Blocker::DifferentValues(changes) => {
            for diff in changes {
                println!(
                    "{:?} aparece {} veces en la hoja actual y {} en la referencia.",
                    diff.value, diff.current, diff.reference
                );
            }
            "Cambió el contenido de la columna. Revisa los valores antes de continuar.".into()
        }
        Blocker::AmbiguousValue(value) => {
            format!("El código {value:?} se repite y su origen es ambiguo.")
        }
        Blocker::Indeterminate { index, .. } => {
            format!("No hay evidencia suficiente en el registro {}.", index + 1)
        }
    };
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn run() -> io::Result<()> {
    println!("Unshuffle Rows\nUsa dos archivos .xlsx con una sola hoja de valores cada uno.");
    let current = Sheet::open(ask("Archivo actual")?.trim_matches('"'))?;
    let reference = Sheet::open(ask("Archivo de referencia")?.trim_matches('"'))?;
    println!("\nColumnas del archivo actual");
    for (i, header) in current.headers().iter().enumerate() {
        println!("  {}. {header}", i + 1);
    }
    let choose = |prompt| {
        ask(prompt)?
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|index| current.headers().get(index))
            .map(String::as_str)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "Número de columna no válido.")
            })
    };
    let columns = Columns {
        key: choose("Número de la clave única")?,
        anchor: choose("Número de la columna de control")?,
        target: choose("Número de la columna que quieres recuperar")?,
    };
    let review = current.review(&reference, columns).map_err(explain)?;
    if review.cycles().is_empty() {
        println!("Todos los códigos coinciden. No se creó ningún archivo.");
        return Ok(());
    }

    let mut decisions = Vec::new();
    for (i, cycle) in review.cycles().iter().enumerate() {
        println!(
            "\nIntercambio {} de {} en {}",
            i + 1,
            review.cycles().len(),
            columns.target
        );
        for change in cycle {
            println!(
                "  {} {:?}   {:?} → {:?}",
                columns.key, change.key, change.before, change.after
            );
        }
        loop {
            match ask("¿Aplicar este intercambio? (s/n)")?
                .to_ascii_lowercase()
                .as_str()
            {
                "s" => {
                    decisions.push(true);
                    break;
                }
                "n" => {
                    decisions.push(false);
                    break;
                }
                _ => println!("Escribe s para aplicar o n para omitir."),
            }
        }
    }

    println!("\nLa copia incluirá los valores y las decisiones. Se usará un formato nuevo.");
    let destination = ask("Ruta de la copia .xlsx (Enter para cancelar)")?;
    let destination = destination.trim_matches('"');
    if destination.is_empty() {
        println!("Se canceló la exportación.");
        return Ok(());
    }
    review.export(destination, &decisions)?;
    println!("Copia verificada y guardada en {destination}");
    Ok(())
}

fn main() -> ExitCode {
    let status = match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if error.kind() == io::ErrorKind::AlreadyExists {
                eprintln!("El destino ya existe. Elige un nombre nuevo para la copia.");
            } else {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    };
    let _ = ask("Pulsa Enter para salir.");
    status
}
