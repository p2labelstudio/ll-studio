"""Builds the clipart library both apps ship: black line drawings that print cleanly on
thermal labels, grouped by subject. The drawings are Lucide icons (ISC licence, see
assets/icons/LICENSE), stored as SVG path data so each app draws them itself.

    python mobile/tools/clipart.py <folder of Lucide .svg files>

Writes assets/clipart.json and copies it into the Android app's assets.
"""
import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from icons import to_path  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT = [ROOT / "assets" / "clipart.json", ROOT / "mobile" / "android" / "app" / "src" / "main" / "assets" / "clipart.json"]

GROUPS = {
    "Shipping": "package package-open package-check truck plane ship train-front bike container forklift weight scale map-pin map-pinned route "
    "navigation umbrella arrow-up-from-line arrow-up arrow-down arrow-left arrow-right move-up shield-check hand thermometer-snowflake "
    "snowflake droplets droplet flame sun cloud-rain recycle trash-2 box boxes archive mailbox mail send home building warehouse store factory",
    "Warnings": "triangle-alert octagon-alert circle-alert circle-x ban skull biohazard radiation zap zap-off flame-kindling fire-extinguisher "
    "cigarette-off hard-hat construction siren shield-alert lock lock-open key eye eye-off ear-off volume-x hand-metal "
    "thermometer thermometer-sun heart-pulse cross first-aid-kit stethoscope syringe pill pill-bottle accessibility",
    "Retail": "tag tags shopping-cart shopping-bag shopping-basket store badge-percent percent badge-indian-rupee indian-rupee wallet "
    "credit-card banknote receipt barcode qr-code scan-barcode gift ticket ticket-percent star heart thumbs-up award badge-check crown "
    "sparkles gem diamond watch glasses shirt footprints baby",
    "Food": "utensils utensils-crossed chef-hat cooking-pot soup salad sandwich pizza hamburger croissant cake cake-slice cookie candy "
    "ice-cream-cone ice-cream-bowl donut egg egg-fried milk milk-off wheat wheat-off bean nut vegan leaf leafy-green carrot apple "
    "cherry grape citrus banana fish fish-off beef drumstick ham coffee cup-soda glass-water wine beer martini bottle-wine refrigerator microwave",
    "Home": "house bed-double sofa armchair lamp lamp-desk bath shower-head toilet washing-machine tv-minimal fan heater air-vent "
    "door-open door-closed blinds key-round plug plug-zap lightbulb paintbrush paint-roller hammer wrench screwdriver drill "
    "scissors ruler tape broom trash shirt book books toy-brick gamepad-2 dumbbell dog cat bird flower flower-2 trees sprout",
    "Office": "folder folder-open file file-text files clipboard clipboard-list clipboard-check notebook notebook-pen book-open bookmark "
    "paperclip pen pencil highlighter eraser stamp calendar calendar-days clock alarm-clock timer hourglass phone smartphone laptop "
    "monitor printer keyboard mouse usb hard-drive server wifi router cable ethernet-port bluetooth battery-full battery-charging "
    "briefcase id-card user users contact presentation chart-column calculator globe link at-sign",
    "Symbols": "check check-check x plus minus equal divide circle square triangle hexagon octagon pentagon star heart diamond-plus "
    "circle-check circle-plus circle-minus circle-help info asterisk hash infinity moon sun cloud "
    "smile frown meh laugh angry hand-heart handshake thumbs-down flag flag-triangle-right pin anchor compass crosshair target "
    "music bell bell-off volume-2 camera image video mic power refresh-cw rotate-cw repeat shuffle",
    "Arrows": "arrow-up arrow-down arrow-left arrow-right arrow-up-right arrow-down-right arrow-down-left arrow-up-left "
    "arrow-big-up arrow-big-down arrow-big-left arrow-big-right chevron-up chevron-down chevron-left chevron-right "
    "chevrons-up chevrons-down chevrons-left chevrons-right corner-down-right corner-up-right corner-down-left corner-up-left "
    "move move-horizontal move-vertical undo-2 redo-2 arrow-left-right arrow-up-down circle-arrow-up circle-arrow-down "
    "circle-arrow-left circle-arrow-right square-arrow-up square-arrow-down trending-up trending-down",
    "Laundry & care": "washing-machine shirt droplet droplets thermometer wind sun-dim iron ban hand snowflake waves sparkles recycle leaf",
    "School": "school graduation-cap backpack book-open-text book-a library pencil-ruler pen-tool palette paintbrush-vertical "
    "calculator microscope flask-conical test-tube test-tubes atom dna globe-2 earth music-2 drama trophy medal apple bus",
}


def body(svg: str) -> list:
    """The drawing as path data; filled parts are marked so the apps fill them."""
    out = []
    for el in ET.fromstring(svg).iter():
        d = to_path(el)
        if d:
            out.append(("F" if el.attrib.get("fill") not in (None, "none") else "") + d)
    return out


def main():
    source = Path(sys.argv[1])
    groups, missing, seen = [], [], set()
    for title, names in GROUPS.items():
        items = []
        for name in names.split():
            file = source / f"{name}.svg"
            if not file.exists():
                missing.append(name)
                continue
            if (title, name) in seen:
                continue
            seen.add((title, name))
            items.append({"id": name, "d": body(file.read_text(encoding="utf-8"))})
        groups.append({"name": title, "items": items})
    text = json.dumps({"viewBox": 24, "stroke": 2, "groups": groups}, separators=(",", ":"))
    for out in OUT:
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(text, encoding="utf-8")
    print(sum(len(g["items"]) for g in groups), "drawings in", len(groups), "groups;", len(text) // 1024, "KB")
    if missing:
        print("not in this Lucide version:", " ".join(sorted(set(missing))))


if __name__ == "__main__":
    main()
