"""Converts the desktop's Lucide SVG icons into Android vector drawables, so both apps
share one icon set. Run from the repository root:  python mobile/tools/icons.py
"""
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "assets" / "icons"
OUT = ROOT / "mobile" / "android" / "app" / "src" / "main" / "res" / "drawable"

# Icons the phone app uses, plus a few Lucide icons the desktop does not need.
NAMES = [
    "printer", "plus", "search", "trash", "copy", "type", "barcode", "qr-code", "square",
    "minus", "calendar-days", "undo", "redo", "save", "chevron-left", "chevron-right",
    "chevron-down", "x", "check", "refresh", "file-plus", "database", "templates", "more",
    "bring-front", "send-back", "bold", "italic", "text-left", "text-center", "text-right",
    "rotate-cw", "lock", "unlock", "eye", "eye-off", "sliders", "tag", "zoom-in", "zoom-out",
    "fit", "table", "layers", "alert", "locate", "scan", "image",
    # Lucide names, for the home, templates, tools and settings screens.
    "house", "layout-grid", "circle-help", "settings", "star", "cloud", "cloud-off", "cloud-upload", "share-2", "download", "upload", "camera", "mic", "signature", "sticker", "frame", "hash", "file-spreadsheet", "file-text", "package", "image-plus", "scan-line", "scan-text", "history", "user", "languages", "palette", "info", "shapes", "circle", "triangle", "arrow-right", "spline", "clock", "list-ordered", "arrow-up", "arrow-down", "columns-2", "crop", "rotate-ccw", "sun", "moon", "truck", "store", "utensils", "gem", "shirt", "cable", "box", "folder", "shield", "warehouse", "zap", "flask-conical", "school", "mail", "message-square-text", "book-open", "smartphone", "key", "trash-2", "log-in", "badge-check", "grid-2x2", "move", "text-cursor-input", "scan-barcode", "table-2", "copy-plus", "heart", "tags", "ruler", "circle-dashed", "file-up", "keyboard", "wand-sparkles", "log-out", "smile", "stamp", "droplets", "layout-dashboard", "app-window", "align-hcenter", "align-vcenter", "monitor", "chevrons-left", "chevrons-right",
]
EXTRA = {
    "chevron-up": '<path d="m18 15-6-6-6 6"/>',
    "gauge": '<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
    "flip-horizontal": '<path d="m3 7 5 5-5 5V7"/><path d="m21 7-5 5 5 5V7"/><path d="M12 20v2"/>'
    '<path d="M12 14v2"/><path d="M12 8v2"/><path d="M12 2v2"/>',
    "bluetooth": '<path d="m7 7 10 10-5 5V2l5 5L7 17"/>',
    "wifi": '<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/>'
    '<path d="M5 12.859a10 10 0 0 1 14 0"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/>',
    "pencil": '<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83'
    'l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>',
    "arrow-left": '<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>',
    "link": '<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/>'
    '<path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>',
    "radar": '<path d="M19.07 4.93A10 10 0 0 0 6.99 3.34"/><path d="M4 6h.01"/>'
    '<path d="M2.29 9.62A10 10 0 1 0 21.31 8.35"/><path d="M16.24 7.76A6 6 0 1 0 8.23 16.67"/>'
    '<path d="M12 18h.01"/><path d="M17.99 11.66A6 6 0 0 1 15.77 16.67"/>'
    '<circle cx="12" cy="12" r="2"/><path d="m13.41 10.59 5.66-5.66"/>',
}


def f(v):
    return float(v)


def to_path(el):
    tag = el.tag.split("}")[-1]
    a = el.attrib
    if tag == "path":
        return a["d"]
    if tag == "line":
        return f"M{a['x1']} {a['y1']}L{a['x2']} {a['y2']}"
    if tag in ("polyline", "polygon"):
        pts = re.findall(r"-?[\d.]+", a["points"])
        pairs = [f"{pts[i]} {pts[i + 1]}" for i in range(0, len(pts), 2)]
        return "M" + "L".join(pairs) + ("Z" if tag == "polygon" else "")
    if tag == "circle":
        cx, cy, r = f(a["cx"]), f(a["cy"]), f(a["r"])
        return f"M{cx - r} {cy}a{r} {r} 0 1 0 {2 * r} 0a{r} {r} 0 1 0 {-2 * r} 0"
    if tag == "ellipse":
        cx, cy, rx, ry = f(a["cx"]), f(a["cy"]), f(a["rx"]), f(a["ry"])
        return f"M{cx - rx} {cy}a{rx} {ry} 0 1 0 {2 * rx} 0a{rx} {ry} 0 1 0 {-2 * rx} 0"
    if tag == "rect":
        x, y, w, h = f(a.get("x", 0)), f(a.get("y", 0)), f(a["width"]), f(a["height"])
        r = min(f(a.get("rx", a.get("ry", 0))), w / 2, h / 2)
        if r <= 0:
            return f"M{x} {y}h{w}v{h}h{-w}Z"
        return (
            f"M{x + r} {y}h{w - 2 * r}a{r} {r} 0 0 1 {r} {r}v{h - 2 * r}a{r} {r} 0 0 1 {-r} {r}"
            f"h{-(w - 2 * r)}a{r} {r} 0 0 1 {-r} {-r}v{-(h - 2 * r)}a{r} {r} 0 0 1 {r} {-r}Z"
        )
    return None


def convert(name, svg):
    root = ET.fromstring(svg)
    paths = []
    for el in root.iter():
        d = to_path(el)
        if d:
            filled = el.attrib.get("fill") not in (None, "none")
            paths.append(
                f'    <path android:pathData="{d}"'
                + (' android:fillColor="#FF000000"' if filled else ' android:fillColor="#00000000"')
                + ' android:strokeColor="#FF000000" android:strokeWidth="2"'
                ' android:strokeLineCap="round" android:strokeLineJoin="round"/>'
            )
    body = "\n".join(paths)
    return (
        '<vector xmlns:android="http://schemas.android.com/apk/res/android"\n'
        '    android:width="24dp" android:height="24dp"\n'
        '    android:viewportWidth="24" android:viewportHeight="24">\n'
        f"{body}\n</vector>\n"
    )


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    wrap = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}</svg>'
    sources = {n: (SRC / f"{n}.svg").read_text(encoding="utf-8") for n in NAMES}
    sources.update({n: wrap.format(body) for n, body in EXTRA.items()})
    for name, svg in sources.items():
        res = "ic_" + name.replace("-", "_")
        (OUT / f"{res}.xml").write_text(convert(name, svg), encoding="utf-8")
    print(f"{len(sources)} icons written to {OUT}")


if __name__ == "__main__":
    sys.exit(main())
