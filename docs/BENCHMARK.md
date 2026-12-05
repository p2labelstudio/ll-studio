# Benchmark scorecard

Re-run with `cargo run --release --bin bench` (compatibility + throughput) and `cargo test`
(format, scan and off-screen UI checks). Latest raw output: `bench/latest.txt`.
Measured 24 Oct 2026 on the development laptop (Windows 11, release build).

## 1. Compatibility

| Check | Method | Result |
|---|---|---|
| BarTender object model | 19 sample `.btw` files vs BarTender's own inventory (count, reference point ±0.15 mm, value, page size) | **177 / 177 objects**, 19 / 19 page sizes |
| BarTender visual fidelity | Our 300 dpi render vs BarTender's own `native.png`, ink F1 with 2 px tolerance | **90.0 % mean** (73.7 – 98.2 %) |
| BarTender native save | Edit text, font, position, barcode value, table position → save → re-read | values and geometry preserved; structural edits refused |
| Weida | Supplied 500-record template: import, every typed field round-trips through save | pass |
| Scannability | All 13 barcode symbologies + QR (L/M/Q/H) rendered at 203 and 300 dpi, decoded with rxing | **56 / 56 decode** |
| Printer languages | TSPL / ZPL / ESC-POS encoders against documented command syntax | pass (unit tests); see "Not yet verified" |
| Printer discovery | Language detected from driver for every installed printer | 4BARCODE → TSPL, Everycom → ESC/POS, others → driver |

Remaining visual differences are expected: BarTender draws printer-resident fonts with
the printer driver's metrics, and its QR encoder picks a different (equally valid) mask.

### Fidelity iterations

| Step | Change | Mean F1 |
|---|---|---|
| 1 | First native reader | 71.2 % |
| 2 | Device-font width, QR readable text | 81.3 % |
| 3 | CR line breaks | 85.8 % |
| 4 | Picture size lookup, trailing whitespace in wrapping | 87.5 % |
| 5 | Readable-text overflow, 0.9 mm text gap, dot rounding | 88.6 % |
| 6 | Device-font width per printer driver | 90.1 % |

## 2. Performance (release build)

| Measure | Result | Before (Codex 0.6.1) |
|---|---|---|
| Open a BarTender document | **1.5 – 4 ms** | 3–20 s through BarTender automation, and only with BarTender installed |
| Render a label at 300 dpi | 6.6 ms mean | — |
| CLI render, process start to PNG | ~95 ms | ~100 ms |
| 500 data labels rendered at 203 dpi | **276 ms** (0.6 ms/label, all cores) | sequential |
| 500 labels encoded as TSPL | 58 ms, 2.9 MB job | — |
| Canvas drag, 300 objects | **1.3 ms/frame** (cached object textures) | whole label re-rendered per change |

Found and fixed during benchmarking: a start-up regression (font index rebuilt every
launch, ~350 ms) now cached on disk.

## 3. UX — task comparison

| Task | Codex 0.6.1 | Now |
|---|---|---|
| Open a `.btw` without BarTender | impossible | Ctrl+O or drag onto window |
| Add a barcode bound to a column | tool, Element tab, field picker, Replace (4 steps) | **B**, click the column chip (2) |
| Print every record | Print tab, Auto page, All remaining, Print (4) | Ctrl+P, All records, Print (3) |
| Print 50 numbered labels without data | not possible (counters needed data) | Ctrl+P, Labels 50, Print |
| Expiry date 90 days out | not possible | `{{date+90d}}` or the "Expiry" chip |
| One bad barcode value | whole preview blank, status error | that object outlined red with the reason on hover |
| Did it print? | "submitted to queue" | printed / offline / out of paper / needs attention |
| Hardware darkness on a TSPL printer | only via Weida's local service | built in (DENSITY), plus speed and gap |
| Undo a drag | 1 step | 1 step (typing and nudging also grouped) |
| Close with unsaved changes | lost silently on Open | Save / Don't save / Cancel |

Interaction checks run off-screen with the real app (`src/app/ui_tests.rs`): click select,
drag with snapping, single-step undo, marquee, keyboard insert, nudge, duplicate and
delete, dialogs in light and dark themes.

## 4. Research notes behind the roadmap

Commercial tools (BarTender 2022, Loftware NiceLabel, ZebraDesigner, CODESOFT) compete on
data-entry forms with record pickers, serialization and date arithmetic, database joins,
centrally managed templates and printer management; reviews mostly complain about support,
driver issues and complexity rather than missing design features. Sources:
[BarTender editions](https://seagullscientific.com/software/bartender-feature-comparison),
[record picker](https://support.seagullsoftware.com/hc/en-us/articles/214448107-Configuring-the-record-picker-Video-6-27-),
[NiceLabel Designer](https://globos.de/en/produkt/nicelabel-designer-software),
[Capterra BarTender reviews](https://www.capterra.com/p/80556/BarTender/reviews/),
[Gartner ZebraDesigner alternatives](https://www.gartner.com/reviews/product/zebradesigner/alternatives),
[TSPL/TSPL2 manual](https://fs.tscprinters.com/system/files/31-0000001-00_tspl_tspl2_programming_3_0.pdf).

Implemented from this: date arithmetic, counters without data, print-time values,
ticked-record printing, printer status, quiet-zone guidance.

## 5. Not yet verified / next loop

- **Physical output.** No job was sent to a real printer during development (the
  4BARCODE is shared from another computer). Use *Save printer file…* to inspect a job,
  then print an alignment sheet.
- **BarTender acceptance** of natively saved files cannot be checked without BarTender.
  The writer only patches fields it has decoded and re-reads its own output.
- **Weida DP27 hardware darkness** used Weida's proprietary service; its protocol is
  undocumented. The DP27 still prints through its Windows driver with tonal darkness.
- Next candidates: printer-native TSPL text and barcode commands (smaller jobs, resident
  fonts), BarTender object insertion, print history with reprint, live database refresh.
