# Industrial printers: plan

Status: planned, not started. Next milestone after plans, teams and billing.

## Where we are

LL Studio prints on **any printer with a Windows driver** (the driver turns our image into
its language), so Zebra, TSC, Honeywell, SATO and Brother already print from the PC today.
What is missing is printing **without a driver**: from the phone, over the network from
Linux or macOS, and with the speed, darkness and status control that native languages give.

| Language / transport | Today |
| --- | --- |
| Windows driver (any printer) | Works (PC) |
| TSPL (TSC, Xprinter, 4BARCODE, Munbyn, Rollo) | Works, PC and phone |
| ZPL (Zebra) | Encoder written; **never verified on a real Zebra** |
| ESC/POS raster, Dothantech, Niimbot, Phomemo, Cat | Works (some experimental) |
| Network 9100, USB, serial, Bluetooth LE/Classic, IPP | Works |

Every language sends the label as **one raster image**, so all fonts, pictures and
barcodes look exactly as designed. Native text and barcodes are an optimisation for later.

## Milestones (in order)

Each step ships separately; each needs a real printer of that family to verify.

1. **ZPL verified on a real Zebra** (ZD421 or ZD230): darkness `~SD`, speed `^PR`, media
   type, gap and black-mark sensing, 203/300 dpi, cutter `^MMC`. Also on a Zebra mobile
   (ZQ520) over Bluetooth Classic. *Effort: 2–3 days with the printer.*
2. **EPL2** (older Zebra/Eltron LP/TLP 2824, 2844): raster `GW`, `D`/`S` darkness/speed,
   `Q` gap. *1–2 days.*
3. **CPCL** (Zebra and Honeywell mobile printers): `EG`/`CG` graphics, `CONTRAST`, `SPEED`,
   journal vs label mode. *2–3 days.*
4. **SBPL** (SATO CL4NX/WS4): `<ESC>GH` graphics, `<ESC>#E` darkness, `<ESC>CS` speed.
   *2–3 days.*
5. **Honeywell / Datamax DPL and Intermec IPL** (PC42, PM45, E-Class): DPL image upload and
   `Hxx` heat; IPL `<STX>` sequences. *3–5 days.*
6. **Brother raster** (QL-800/820NWB, PT-P750W; TD-4 series speaks ZPL emulation): raster
   command set over USB, network and Bluetooth, auto-cut, two-colour red/black on QL-800.
   *3–5 days.*
7. **Status read-back** for all native languages: paper out, head open, ribbon out, paused,
   via `~HS` (ZPL), `<ESC>!?` (TSPL), SNMP on network printers, ESC/POS `DLE EOT`; shown as
   the printer's status chip and before each job. *1–2 weeks.*
8. **Native text and barcodes** (optional): send fonts and barcodes as printer commands
   when they match the printer's own (smaller jobs, faster on 600 dpi and long runs).
   *2–4 weeks.*
9. **RFID** (Zebra ZT411 RFID, SATO CL4NX RFID): encode EPC per data record (`^RF`/`^RFW`),
   verify, and log the TID in the print log. Needs RFID hardware and tags. *1–2 weeks.*
10. **Industrial extras**: cutter/peeler/rewinder modes, 600 dpi, labels up to 4 × 12 in,
    multiple printers in a pool (round-robin for big runs). *1–2 weeks.*

## What we need from the owner

- A Zebra (desktop ZD-series ideal) for step 1; then loan or purchase one printer per family,
  or a partner shop willing to run test prints.
- For RFID: one RFID printer and a roll of UHF tags.

## How it fits the plans

Native languages and status read-back are available on every plan (a printer is a printer).
RFID, printer pools and native barcodes fit Business and Enterprise.
