# BarTender `.btw` format notes

Established by comparing 19 real documents (BarTender 11.5 and 2022) with BarTender's own
object model (`tests/fixtures/btw-reference/*/inspection.json`, exported earlier through
the BarTender API). Implementation: `src/formats/btw.rs`. Tests check every sample against
the reference for object count, reference-point position (±0.15 mm), value and page size.

## Container

```
"\r\nBar Tender Format File\r\n(c) …\r\n" dashes
"Application: Version=…" / "Document: …ArchiveVersion=113002" / "Printer: Name=…"
"<Metadata>…<TemplateSize>60 x 40 mm</TemplateSize><Printer>…</Printer>…</Metadata>\r\n"
dashes "\r\n"
0x1A, u32 archive version, 8 bytes, u32 version, u32 100, u32 10002,
CString document comment, u32,
u32 length + PNG preview (square, label centred on grey, ~300 dpi),
u32 length + PNG mask,
2 bytes,
zlib stream → MFC CArchive object graph
```

There is no checksum beyond zlib's own, so the body can be patched and recompressed.

## Object archive

Standard MFC serialization. A class first appears as `FFFF schema:u16 len:u16 ASCII name`;
later objects of that class are written as the tag `0x8000 | index`, where classes and
objects share one running index starting at 1 (a new class uses two indices: itself and
its first object).

Strings are MFC `CString`: wide strings `FF FE FF` + length (u8, or `FF`+u16, or
`FFFF FF`+u32) + UTF-16LE; narrow strings (embedded XML) the same without `FF FE FF`.

Design classes seen: `TextData`, `TableData`, `BcQrcodeData`, `BcC128Data`, `PictureData`,
`ShapeData` (plus `ImageHandle`/`ImageHandleRef` inside pictures). Document-level records
(`BackgroundData`, `DialogData`, `NumberFormatData`) follow the last object.

### Common object header

| Offset | Field |
|---|---|
| +0 | i32 X, thousandths of an inch, at the reference point |
| +4 | i32 Y |
| +8, +12 | i32 (zero in samples) |
| +16 | i32 rotation in quarter turns |
| +20 | CString data-source path |
| after it, +19 | u8 reference point: 0 TL, 1 TC, 2 TR, 3 CL, 4 C, 5 CR, 6 BL, 7 BC, 8 BR |

The object name is the CString immediately before the 15-byte class GUID
`8BE69CE2 82D62B46 963519DC 91A038`.

### Values

Each data source stores an input-mask placeholder CString `(???) ???-????`, an empty
CString, four bytes, then the **value** CString. A text object can hold several sources
(runs); BarTender shows them concatenated. Barcodes write the value twice (`value`, one
byte, `value`). Line breaks are CR.

### Text

`LOGFONTW` per run (written twice): negative em height in **twips**, width, escapement,
orientation, weight, italic, underline, strike-out, charset, four precision bytes, 32-wchar
face. Printer-resident faces (e.g. "Xprinter Sans Serif") have no PC outline; BarTender
lays them out with driver metrics (the 4BARCODE driver's sans runs ≈9 % narrower than Arial).

After the first value: +21 u8 paragraph style (0 single line, 1 paragraph), +33 i32
paragraph width (mils).

### Barcodes

After the second value copy: +16 i32 X-dimension (mils × 100), +22 i32 bar height (mils).
Readable text sits 0.9 mm below the symbol and may be wider than it. QR size is
modules × X-dimension with no quiet zone.

### Shapes and pictures

Shapes: after the name GUID, CString shape name (`Chevron`, …), i32, CString `Thickness`,
f32 thickness (points), i32 height, i32 width (mils). Rotation from the header.

Pictures: an embedded file (`CString "png"`, u32 length, PNG bytes); size as i32 height,
i32 width, i32 1000 just before the first `<ErrorHandling>` string.

### Tables

`TableData` holds a UTF-8 XML fragment (`<BarTenderDocument><Table FixedWidth=… ReferencePoint=…>`)
with rows, columns and cell padding (0.02 in). Cell contents are ordinary `TextData`
objects positioned in the cells.

### Page

Marker `FFFF 0000 FFFF ?? 01 00 00`, then i32 paper width, height, three i32, two side
gaps, label width, height (mils). Documents without it fall back to `TemplateSize`.

## Saving

`save` re-reads the original archive, maps edited objects by name and patches X/Y, value
strings, LOGFONT heights, paragraph width, barcode X-dimension and height, shape size and
table XML, back to front so offsets stay valid; then recompresses and regenerates the
preview PNG. The result is re-read before being returned. Adding, deleting or restacking
objects would renumber MFC references and is refused.
