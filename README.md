# Unshuffle Rows

**Fix a spreadsheet column that was sorted on its own. Keep the edits made afterward.**

Unshuffle Rows puts misplaced values back in their rows. With **Smart Recovery**, you can use the other columns in one CSV or Excel file to find where a price, tracking code or email belongs. If you have an earlier copy, you can also [compare the two files](#recover-with-a-reference-file). Review every exchange before saving a new workbook. Everything runs locally on Windows and Linux.

**[Windows x64 · MSI](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/Unshuffle-Rows-0.2.0-x64.msi)** &nbsp; · &nbsp; **[Ubuntu x64 · DEB](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/unshuffle-rows_0.2.0_amd64.deb)** &nbsp; · &nbsp; [Release notes](https://github.com/CANTARERO8/Unshuffle/releases/tag/v0.2.0) &nbsp; · &nbsp; [SHA-256 checksums](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/SHA256SUMS)

## Smart Recovery

**New in v0.2.0** · One file is enough when another column can explain the mix-up.

![Smart Recovery tracing the unit price of 800 back to the first row, where 2 units total 1600.](assets/smart-recovery.png)

### Try it with five orders

1. Choose **EN** in the top bar, then **Smart Recovery**. Leave **Quantity × price = total** selected.
2. Click **Try example** to load [smart.csv](examples/smart.csv) with the columns already selected. Click **Analyze file**.
3. The first record lists two units and a total of 1600, but its price is 20. The second record has the missing price of 800. Choose **Preview correction** to see both prices move.
4. Approve the first exchange and skip the second. **Save a copy** writes two corrected cells and logs all four proposals.

### Choose a relationship

For your own data, drop one file into the main window or open it from **Smart Recovery**. Select the columns yourself. Pick a rule only if you trust the supporting columns.

| Relationship | How it finds a candidate | What to check |
| --- | --- | --- |
| Quantity × price = total | Divide each total by its quantity and look for the exact price in the same file. | Each line total must be exact. Taxes, discounts or rounding can break this relationship. |
| Code inside text | The note `Entrega G-705` contains the complete tracking code `G-705`. | Codes are case-sensitive. Letters, digits, hyphens and underscores belong to the same token. |
| Name and email | `María López` matches the local part of `maria.lopez@example.org` after normalization. | **Probable match.** Check the person's identity before approving. Aliases and ambiguous names can prevent recovery. |

Prices use exact decimal arithmetic with up to six decimal places. Use positive quantities, nonnegative amounts and one currency. For decimal commas use one or two fractional digits. A bare `1,200` is ambiguous.

The rule must account for the entire column. Missing values, conflicting assignments or multiple possible sources stop the review. Unshuffle can rearrange existing values only. A match shows that a rule holds. You decide whether it reflects the original data.

## Recover with a reference file

![Unshuffle Rows tracing tracking code G-701 from order 0431 in the current file to order 0432 in the reference. Four lines cross and two stay straight.](assets/review.png)

### Try it with six orders

Yesterday, order **0431** had tracking code **G-705**. Today, someone sorted just the tracking column. A teammate then marked the order as delivered. Restoring yesterday's file would undo that update.

The app opens with this example. Choose **EN** in the top bar for English. Select order **0431** and follow the highlighted line. Its current code, **G-701**, belongs to **0432**. Choose **Preview correction** to see the lines straighten.

| Order 0431 | Yesterday's reference | Current file | Corrected copy |
| --- | --- | --- | --- |
| Tracking code | G-705 | G-701 | **G-705** |
| Delivery status | En camino | Entregado | **Entregado** |

Four orders are linked in one exchange, **0431 → 0432 → 0434 → 0435 → 0431**. Fixing only the first row would leave two orders with G-705. Approving the full exchange returns each code to its owner exactly once.

### Compare your own files

1. Choose **Open files** or drop two files into the window. Put the current table first and the trusted reference second. For a practice run, use [current.csv](examples/current.csv) and [reference.csv](examples/reference.csv).
2. Choose three different headers that appear in both files. Rows and columns can be in different orders.

   | Field | What to choose | Example |
   | --- | --- | --- |
   | Unique key | A stable identifier for each record | `Pedido` (order number) |
   | Cross-check | An independent value that should still match | `Destino` (city) |
   | Column to recover | The text codes that moved | `Guía` (tracking code) |

3. Choose **Compare files**. Use the arrow keys or click a row to trace a code. Larger exchanges appear in a scrollable table with current and proposed values.
4. Approve or skip each exchange. Choose **Save a copy** and give the workbook a new `.xlsx` filename. The app leaves both inputs alone and refuses to overwrite an existing file.

## What the export contains

- **Datos** keeps the current row order and applies only the approved replacements.
- **Registro de cambios** lists each proposed change, the source and destination cells, the old and proposed values, and the decision. Skipped exchanges stay in the log. Smart Recovery adds the rule, evidence cells and confidence for each proposal.

Unshuffle reopens both sheets and verifies their values before saving the copy. The interface supports English and Spanish. Sheet names and log labels are in Spanish.

## When recovery stops

If a new code such as `G-809` replaces an old one, copying yesterday's column could erase a real update. When comparing two files, Unshuffle stops when the code counts differ, a key is missing or duplicated, a cross-check changes, or a repeated code makes the route ambiguous. Even a perfect exchange can be intentional, so you make the final decision.

**Input limits.** Use UTF-8 CSV with a comma, semicolon, or tab delimiter, or a single-sheet XLSX with plain values and text headers. Keep identifiers with leading zeros as text. Unshuffle excludes formulas, cell errors, merged cells, macros, and multi-sheet inputs. The output uses fresh formatting and preserves supported cell values and types.

## Install

| Platform | Instructions |
| --- | --- |
| Windows 11 x64 | Open the [MSI](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/Unshuffle-Rows-0.2.0-x64.msi) and start **Unshuffle Rows** from the Start menu. The installer applies to your account. Close the app before updating it. |
| Ubuntu 24.04 x64 | Download the [DEB](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/unshuffle-rows_0.2.0_amd64.deb) and run `sudo apt install ./unshuffle-rows_0.2.0_amd64.deb` from the download directory. Open the app from the launcher or run `unshuffle-rows`. |

The packages are unsigned. You can compare the installer hashes with [SHA256SUMS](https://github.com/CANTARERO8/Unshuffle/releases/download/v0.2.0/SHA256SUMS) using `Get-FileHash` on Windows or `sha256sum` on Linux. Ubuntu may download dependencies during installation. The app itself works offline without an account or server.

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
| [Smart Recovery](src/smart.rs) | Matches existing values to evidence in a single table. The [tests](tests/smart.rs) cover ambiguous matches, exact arithmetic and the audit log. |
| [Workbook adapter](src/excel.rs) | Reads typed cells with Calamine and writes a verified Excel copy with rust_xlsxwriter. |
| [Desktop session](src/session.rs) | Keeps the loaded data in memory so later disk edits cannot change an approved proposal. |
| [Review interface](src/review.rs) | Draws the routes and previews changes with egui and eframe. |

The [engine tests](tests/recovery.rs) cover all 720 permutations of the six sample codes. The [workbook tests](tests/excel.rs) check type preservation, selective approval, and safe export. The [session tests](src/session.rs) check route direction and independent decisions.

### Package a release

After `cargo build --release --locked --bin unshuffle-rows`, run the script for your platform.

- **Windows** — Run `./packaging/windows/build.ps1 -WixBin C:\path\to\wix` with the folder containing the [WiX 3.14.1 binaries](https://github.com/wixtoolset/wix3/releases/tag/wix3141rtm). The script checks the restart settings inside the resulting MSI.
- **Ubuntu** — Run `sh packaging/linux/build.sh` with `dpkg-deb` available.

Both scripts write to `target/installers`. The manual [Desktop installers workflow](.github/workflows/installers.yml) builds and tests the packages on disposable GitHub-hosted runners. The Ubuntu job also runs the [Smart Recovery example](packaging/linux/test-smart.sh) in the installed app and captures the review screens.

The app embeds Adobe [Source Serif 4](assets/fonts/source-serif-LICENSE.md) and [Source Sans 3](assets/fonts/source-sans-LICENSE.md) under the SIL Open Font License.
