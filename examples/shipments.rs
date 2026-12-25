//! Interactive review of the two bundled CSVs. All edits stay in memory.
use std::io::{self, Write};
use unshuffle_rows::{Columns, Table, analyze};

fn main() -> io::Result<()> {
    let current = Table::read_csv(&include_bytes!("current.csv")[..], b',')?;
    let reference = Table::read_csv(&include_bytes!("reference.csv")[..], b',')?;
    let columns = Columns {
        key: "Pedido",
        anchor: "Destino",
        target: "Guía",
    };
    let review = analyze(&current, &reference, columns).expect("valid shipment fixtures");

    println!("Unshuffle Rows\nEjemplo de recuperación sin guardar archivos.\n");
    let result = review.recover(|cycle| {
        println!("Intercambio de {} guías", cycle.len());
        for change in cycle {
            let destination = &current.rows[change.current_index][1];
            println!(
                "  {}  {:12}  {} → {}",
                change.key, destination, change.before, change.after
            );
        }
        print!("\n¿Aplicar el intercambio a la copia de prueba? (s/N) ");
        let mut answer = String::new();
        io::stdout().flush().is_ok()
            && io::stdin().read_line(&mut answer).is_ok()
            && answer.trim().eq_ignore_ascii_case("s")
    });

    println!("\nPedido  Destino       Guía    Estado");
    for row in &result.rows {
        println!("{:6}  {:12}  {:6}  {}", row[0], row[1], row[2], row[3]);
    }
    let pending = analyze(&result, &reference, columns).expect("valid recovered shipments");
    println!("\nIntercambios pendientes: {}", pending.cycles().len());
    println!("Pulsa Enter para salir.");
    io::stdin().read_line(&mut String::new())?;
    Ok(())
}
