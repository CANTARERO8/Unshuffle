# Unshuffle Rows

**Fix a spreadsheet column that was sorted on its own. Keep the edits made afterward.**

Unshuffle Rows compares a CSV or Excel file with a trusted earlier copy. Follow each misplaced code to its original row, preview the correction, and export a new workbook with a record of every decision. Everything runs locally on Windows and Linux.

**[Windows x64 · MSI](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/Unshuffle-Rows-0.1.0-x64.msi)** &nbsp; · &nbsp; **[Ubuntu x64 · DEB](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/unshuffle-rows_0.1.0_amd64.deb)** &nbsp; · &nbsp; [Release notes](https://github.com/CANTARERO8/Unshuffle/releases/tag/v0.1.0) &nbsp; · &nbsp; [SHA-256 checksums](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/SHA256SUMS)

![Unshuffle Rows tracing tracking code G-701 from order 0431 in the current file to order 0432 in the reference. Four lines cross and two stay straight.](assets/review.png)

## Try it with six orders

Yesterday, order **0431** had tracking code **G-705**. Today, someone sorted just the tracking column. A teammate then marked the order as delivered. Restoring yesterday's file would undo that update.

The app opens with this example. Choose **EN** in the top bar for English. Select order **0431** and follow the highlighted line. Its current code, **G-701**, belongs to **0432**. Choose **Preview correction** to see the lines straighten.

| Order 0431 | Yesterday's reference | Current file | Corrected copy |
| --- | --- | --- | --- |
| Tracking code | G-705 | G-701 | **G-705** |
| Delivery status | En camino | Entregado | **Entregado** |

Four orders are linked in one exchange, **0431 → 0432 → 0434 → 0435 → 0431**. Fixing only the first row would leave two orders with G-705. Approving the full exchange returns each code to its owner exactly once.

## Use your own files

1. Choose **Open files** or drop two files into the window. Put the current table first and the trusted reference second. For a practice run, use [current.csv](examples/current.csv) and [reference.csv](examples/reference.csv).
2. Choose three different headers that appear in both files. Rows and columns can be in different orders.

   | Field | What to choose | Example |
   | --- | --- | --- |
   | Unique key | A stable identifier for each record | `Pedido` (order number) |
   | Cross-check | An independent value that should still match | `Destino` (city) |
   | Column to recover | The text codes that moved | `Guía` (tracking code) |

3. Choose **Compare files**. Use the arrow keys or click a row to trace a code. Larger exchanges appear in a scrollable table with current and proposed values.
4. Approve or skip each exchange. Choose **Save a copy** and give the workbook a new `.xlsx` filename. The app leaves both inputs alone and refuses to overwrite an existing file.

### What the export contains

- **Datos** keeps the current row order and applies only the approved replacements.
- **Registro de cambios** lists each proposed change, the key, both cell addresses, the old and proposed values, and the decision. Skipped exchanges stay in the log.

Unshuffle reopens both sheets and verifies their values before saving the copy. The interface supports English and Spanish. Sheet names and log labels are in Spanish.

### When recovery stops

If a new code such as `G-809` replaces an old one, copying yesterday's column could erase a real update. Unshuffle stops when the code counts differ, a key is missing or duplicated, a cross-check changes, or a repeated code makes the route ambiguous. Even a perfect exchange can be intentional, so you make the final decision.

**Input limits.** Use UTF-8 CSV with a comma, semicolon, or tab delimiter, or a single-sheet XLSX with plain values and text headers. Keep identifiers with leading zeros as text. The first release excludes formulas, cell errors, merged cells, macros, and multi-sheet inputs. The output uses fresh formatting and preserves supported cell values and types.

## Install

| Platform | Instructions |
| --- | --- |
| Windows 11 x64 | Open the [MSI](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/Unshuffle-Rows-0.1.0-x64.msi) and start **Unshuffle Rows** from the Start menu. The installer applies to your account. Close the app before updating it. |
| Ubuntu 24.04 x64 | Download the [DEB](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/unshuffle-rows_0.1.0_amd64.deb) and run `sudo apt install ./unshuffle-rows_0.1.0_amd64.deb` from the download directory. Open the app from the launcher or run `unshuffle-rows`. |

The packages are unsigned. You can compare the installer hashes with [SHA256SUMS](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.1.0/SHA256SUMS) using `Get-FileHash` on Windows or `sha256sum` on Linux. Ubuntu may download dependencies during installation. The app itself works offline without an account or server.

## Build from source

Use stable Rust and Cargo. Windows builds need the Visual Studio C++ build tools or a working MinGW toolchain. Linux needs a C linker, X11 or Wayland, OpenGL, and a desktop file portal.

```sh
git clone https://github.com/CANTARERO8/Unshuffle.git
cd Unshuffle
cargo run --release --locked
cargo test --release --locked --all-targets
```

For a terminal-only walkthrough, run `cargo run --locked --example shipments` for the bundled CSVs or `cargo run --locked --example excel` for your own Excel files. Both examples use Spanish prompts.

### Inside the project

| Component | Responsibility |
| --- | --- |
| [Recovery engine](src/lib.rs) | Aligns records by key, checks value counts, and decomposes a permutation into independent cycles. |
| [Workbook adapter](src/excel.rs) | Reads typed cells with Calamine and writes a verified Excel copy with rust_xlsxwriter. |
| [Desktop session](src/session.rs) | Keeps the loaded data in memory so later disk edits cannot change an approved proposal. |
| [Review interface](src/review.rs) | Draws the routes and previews changes with egui and eframe. |

The [engine tests](tests/recovery.rs) cover all 720 permutations of the six sample codes. The [workbook tests](tests/excel.rs) check type preservation, selective approval, and safe export. The [session tests](src/session.rs) check route direction and independent decisions.

### Package a release

After `cargo build --release --locked --bin unshuffle-rows`, run the script for your platform.

- **Windows** — Run `./packaging/windows/build.ps1 -WixBin C:\path\to\wix` with the folder containing the [WiX 3.14.1 binaries](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm). The script checks the restart settings inside the resulting MSI.
- **Ubuntu** — Run `sh packaging/linux/build.sh` with `dpkg-deb` available.

Both scripts write to `target/installers`. The manual [Desktop installers workflow](.github/workflows/installers.yml) builds and tests the packages on disposable GitHub-hosted runners.

The app embeds Adobe [Source Serif 4](assets/fonts/source-serif-LICENSE.md) and [Source Sans 3](assets/fonts/source-sans-LICENSE.md) under the SIL Open Font License.
