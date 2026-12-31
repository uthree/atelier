#!/usr/bin/env python3
"""Draw Atelier app marks: a two-letter element symbol in a dark glass lens framed by a vivid
element-coloured crystal bezel with crossed atomic orbit rings.

    python3 tools/app-icon/make_icons.py            # every app with ship = true, and the sheets
    python3 tools/app-icon/make_icons.py --only auris-studio --no-sheets
    python3 tools/app-icon/make_icons.py --no-sheets --title-bar examples/common/app-icons
    python3 tools/app-icon/make_icons.py --only auris-studio --out build/icons

The last form is what the release workflow runs (.github/actions/app-icon).

The rules these numbers follow are in doc/app-icons.md. Needs fonttools, uharfbuzz, resvg-py
and Pillow, and Inter Display (Bold and SemiBold) installed or passed with --font-dir.
"""

from __future__ import annotations

import argparse
import colorsys
import io
import math
import subprocess
import tomllib
from dataclasses import dataclass
from pathlib import Path

import resvg_py
import uharfbuzz as hb
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
ART = 1024

# Element colours: the bezel, orbit and glow seed. Taken from the backdrop palettes
# (src/backdrop.rs) so the icons and the welcome screens share hues.
ELEMENTS = {
    "gold": 0xFFD36B,
    "orange": 0xFF8A3D,
    "crimson": 0xE8455A,
    "rose": 0xFF6F91,
    "violet": 0x9B6BFF,
    "blue": 0x3F8CFF,
    "cyan": 0x4FD8FF,
    "seaglass": 0x9FF7E0,
    "green": 0x8FE08A,
    "lime": 0xE6F27A,
    "graphite": 0xB8BAC2,
}

# Construction, as fractions of the tile's side.
BEZEL = 0.068
BEZEL_SMALL = 0.084
CAP_HEIGHT = 0.37
CAP_HEIGHT_SMALL = 0.42
MAX_SYMBOL_WIDTH = 0.62
OPTICAL_LIFT = 0.01
SQUIRCLE_EXPONENT = 5.0
TRACKING = -0.02  # of the em, between the two letters

# Orbit geometry inside the lens, as fractions of the tile's side.
ORBIT_RX = 0.352
ORBIT_RY = 0.161
ORBIT_ANGLE_DEG = 32.0
ELECTRON_DX = 0.298
ELECTRON_DY = -0.186
ELECTRON_R = 0.025
ELECTRON_HALO_R = 0.049

# Shared dark optical glass lens (same across the whole suite).
LENS_TOP = "#1e222b"
LENS_BOTTOM = "#101218"
GLYPH_WHITE = "#ffffff"

# macOS draws its icons on an 824 tile inside the 1024 canvas, with a shadow.
MACOS_TILE = 824


# Colour ---------------------------------------------------------------------------------------


def rgb(value: int) -> tuple[float, float, float]:
    return ((value >> 16) & 255) / 255, ((value >> 8) & 255) / 255, (value & 255) / 255


def hex_of(color: tuple[float, float, float]) -> str:
    return "#" + "".join(f"{round(max(0, min(1, c)) * 255):02x}" for c in color)


def mix(
    a: tuple[float, float, float],
    b: tuple[float, float, float],
    t: float,
) -> tuple[float, float, float]:
    return tuple(av + (bv - av) * t for av, bv in zip(a, b))


def hls(h: float, l: float, s: float):
    return colorsys.hls_to_rgb(h, max(0, min(1, l)), max(0, min(1, s)))


@dataclass
class Palette:
    seed: tuple[float, float, float]
    rim_bottom: tuple[float, float, float]
    metal: list[tuple[float, tuple[float, float, float]]]


def palette(element: str) -> Palette:
    seed = rgb(ELEMENTS[element])
    rim_bottom = mix(seed, (0.0, 0.0, 0.0), 0.18)
    h, _l, s = colorsys.rgb_to_hls(*seed)
    # The metal finish: a chrome ramp in the element's hue, bright sky above a dark horizon.
    metal = [
        (0.00, hls(h, 0.94, s * 0.55)),
        (0.36, hls(h, 0.78, s * 0.85)),
        (0.50, hls(h, 0.36, s * 0.70)),
        (0.56, hls(h, 0.60, s * 0.85)),
        (0.80, hls(h, 0.82, s * 0.75)),
        (1.00, hls(h, 0.64, s * 0.80)),
    ]
    return Palette(seed, rim_bottom, metal)


# Type -----------------------------------------------------------------------------------------


class Face:
    def __init__(self, path: Path):
        self.path = path
        self.font = TTFont(path)
        self.glyphs = self.font.getGlyphSet()
        self.order = self.font.getGlyphOrder()
        self.upem = self.font["head"].unitsPerEm
        self.cap = self.font["OS/2"].sCapHeight
        blob = hb.Blob.from_file_path(str(path))
        self.hb = hb.Font(hb.Face(blob))

    def outline(self, text: str, cap_px: float, tracking: float = 0.0):
        """The text's outline as an SVG path, scaled so capitals are `cap_px` tall, with the
        origin on the baseline at the left of the first glyph; and its horizontal ink bounds."""
        buf = hb.Buffer()
        buf.add_str(text)
        buf.guess_segment_properties()
        hb.shape(self.hb, buf, {"kern": True})
        scale = cap_px / self.cap
        pen = SVGPathPen(self.glyphs)
        x = 0.0
        ink_left = None
        ink_right = 0.0
        for index, (info, pos) in enumerate(zip(buf.glyph_infos, buf.glyph_positions)):
            name = self.order[info.codepoint]
            glyph = self.glyphs[name]
            # Flip y: font units go up, SVG goes down.
            t = TransformPen(pen, (scale, 0, 0, -scale, (x + pos.x_offset) * scale, 0))
            glyph.draw(t)
            bounds = self._bounds(name)
            if bounds:
                left = (x + pos.x_offset + bounds[0]) * scale
                right = (x + pos.x_offset + bounds[2]) * scale
                ink_left = left if ink_left is None else min(ink_left, left)
                ink_right = max(ink_right, right)
            x += pos.x_advance
            if index < len(text) - 1:
                x += tracking * self.upem
        return pen.getCommands(), (ink_left or 0.0), ink_right

    def _bounds(self, name: str):
        from fontTools.pens.boundsPen import BoundsPen

        pen = BoundsPen(self.glyphs)
        self.glyphs[name].draw(pen)
        return pen.bounds


def find_font(font_dir: Path | None, style: str) -> Path:
    file = f"InterDisplay-{style}.otf"
    if font_dir:
        return font_dir / file
    out = subprocess.run(
        ["fc-match", "-f", "%{file}", f"Inter Display:style={style}"],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    if "InterDisplay" not in out:
        raise SystemExit(f"Inter Display {style} not found; pass --font-dir")
    return Path(out)


# Drawing --------------------------------------------------------------------------------------


def squircle(x: float, y: float, size: float, steps: int = 256) -> str:
    """A superellipse (continuous corners, as macOS and Glass capsules draw them)."""
    r = size / 2
    cx, cy = x + r, y + r
    n = SQUIRCLE_EXPONENT
    points = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s = math.cos(t), math.sin(t)
        px = cx + r * math.copysign(abs(c) ** (2 / n), c)
        py = cy + r * math.copysign(abs(s) ** (2 / n), s)
        points.append(f"{px:.2f},{py:.2f}")
    return "M" + " L".join(points) + " Z"


@dataclass
class Mark:
    symbol: str
    element: str


def mark_of(app: dict) -> Mark:
    return Mark(app["symbol"], app["element"])


def draw(
    mark: Mark,
    faces: dict[str, Face],
    *,
    form: str = "standard",  # standard | macos
    # standard (>= 48 px) | small (<= 32 px)
    detail: str = "standard",
    finish: str = "flat",  # flat | metal
    guides: bool = False,
) -> str:
    p = palette(mark.element)
    seed_hex = hex_of(p.seed)
    rim_bot_hex = hex_of(p.rim_bottom)

    if form == "macos":
        size = MACOS_TILE
        x0 = y0 = (ART - MACOS_TILE) / 2
        y0 -= 10  # leave room for the shadow below, as Apple's grid does
    else:
        size = ART
        x0 = y0 = 0.0

    cx = x0 + size / 2
    cy = y0 + size / 2
    tile = squircle(x0, y0, size)
    inset = (BEZEL_SMALL if detail == "small" else BEZEL) * size
    lens = squircle(x0 + inset, y0 + inset, size - inset * 2)

    cap = (CAP_HEIGHT_SMALL if detail == "small" else CAP_HEIGHT) * size
    bold = faces["Bold"]
    path, left, right = bold.outline(mark.symbol, cap, TRACKING)
    width = right - left
    limit = MAX_SYMBOL_WIDTH * size
    if width > limit:
        scale = limit / width
        cap *= scale
        path, left, right = bold.outline(mark.symbol, cap, TRACKING)
        width = right - left
    gx = x0 + (size - width) / 2 - left
    baseline = cy + cap / 2 - OPTICAL_LIFT * size

    defs = [
        (
            f'<linearGradient id="rim" x1="0" y1="0" x2="0.2" y2="1">'
            f'<stop offset="0" stop-color="{seed_hex}"/>'
            f'<stop offset="1" stop-color="{rim_bot_hex}"/></linearGradient>'
        ),
        (
            f'<linearGradient id="lens" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" stop-color="{LENS_TOP}"/>'
            f'<stop offset="1" stop-color="{LENS_BOTTOM}"/></linearGradient>'
        ),
        (
            f'<radialGradient id="glow" cx="50%" cy="50%" r="54%">'
            f'<stop offset="0" stop-color="{seed_hex}" stop-opacity="0.40"/>'
            f'<stop offset="0.7" stop-color="{seed_hex}" stop-opacity="0.08"/>'
            f'<stop offset="1" stop-color="{seed_hex}" stop-opacity="0"/></radialGradient>'
        ),
        f'<clipPath id="tile"><path d="{tile}"/></clipPath>',
        f'<clipPath id="lens_clip"><path d="{lens}"/></clipPath>',
    ]
    body = []

    # Outer vivid element-coloured crystal bezel.
    if form == "macos":
        defs.append(
            '<filter id="shadow" x="-20%" y="-20%" width="140%" height="140%">'
            '<feDropShadow dx="0" dy="10" stdDeviation="12" flood-color="#000" '
            'flood-opacity="0.32"/></filter>'
        )
        body.append(f'<path d="{tile}" fill="url(#rim)" filter="url(#shadow)"/>')
    else:
        body.append(f'<path d="{tile}" fill="url(#rim)"/>')

    if detail != "small":
        defs.append(
            '<linearGradient id="sheen" x1="0" y1="0" x2="0" y2="1">'
            '<stop offset="0" stop-color="#fff" stop-opacity="0.22"/>'
            '<stop offset="0.42" stop-color="#fff" stop-opacity="0"/></linearGradient>'
        )
        body.append(
            f'<rect x="{x0:.1f}" y="{y0:.1f}" width="{size:.1f}" height="{size:.1f}" '
            f'fill="url(#sheen)" clip-path="url(#tile)"/>'
        )

    # Inner shared dark optical glass lens.
    lens_layers = [
        f'<rect x="{x0:.1f}" y="{y0:.1f}" width="{size:.1f}" height="{size:.1f}" fill="url(#lens)"/>',
        f'<rect x="{x0:.1f}" y="{y0:.1f}" width="{size:.1f}" height="{size:.1f}" fill="url(#glow)"/>',
    ]

    if detail != "small":
        rx = ORBIT_RX * size
        ry = ORBIT_RY * size
        sw1 = 0.014 * size
        sw2 = 0.011 * size
        ex = ELECTRON_DX * size
        ey = ELECTRON_DY * size
        er = ELECTRON_R * size
        ehr = ELECTRON_HALO_R * size
        lens_layers.append(
            f'<g transform="translate({cx:.2f} {cy:.2f})">'
            f'<ellipse rx="{rx:.2f}" ry="{ry:.2f}" transform="rotate(-{ORBIT_ANGLE_DEG:g})" '
            f'fill="none" stroke="{seed_hex}" stroke-opacity="0.62" stroke-width="{sw1:.2f}"/>'
            f'<ellipse rx="{rx:.2f}" ry="{ry:.2f}" transform="rotate({ORBIT_ANGLE_DEG:g})" '
            f'fill="none" stroke="{seed_hex}" stroke-opacity="0.34" stroke-width="{sw2:.2f}"/>'
            f'<circle cx="{ex:.2f}" cy="{ey:.2f}" r="{ehr:.2f}" fill="{seed_hex}" fill-opacity="0.28"/>'
            f'<circle cx="{ex:.2f}" cy="{ey:.2f}" r="{er:.2f}" fill="{seed_hex}"/>'
            f"</g>"
        )

    if finish == "metal":
        stops = "".join(f'<stop offset="{o}" stop-color="{hex_of(c)}"/>' for o, c in p.metal)
        defs.append(
            f'<linearGradient id="metal" gradientUnits="userSpaceOnUse" x1="0" y1="{-cap:.1f}" '
            f'x2="0" y2="0">{stops}</linearGradient>'
        )
        glyph_fill = "url(#metal)"  # in the glyphs' own space: the baseline is y = 0
    else:
        glyph_fill = GLYPH_WHITE

    lens_layers.append(
        f'<path transform="translate({gx:.2f} {baseline:.2f})" d="{path}" fill="{glyph_fill}"/>'
    )
    body.append(f'<g clip-path="url(#lens_clip)">{"".join(lens_layers)}</g>')

    if guides:
        body.append(guide_lines(x0, y0, size, inset, cap, baseline))

    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {ART} {ART}" width="{ART}" height="{ART}">'
        f'<defs>{"".join(defs)}</defs>{"".join(body)}</svg>'
    )


def guide_lines(x0: float, y0: float, size: float, inset: float, cap: float, baseline: float) -> str:
    c = "#ff3b8d"
    lines = []

    def h(y: float, dash: bool = False):
        d = ' stroke-dasharray="10 8"' if dash else ""
        lines.append(
            f'<line x1="{x0:.1f}" y1="{y:.1f}" x2="{x0 + size:.1f}" y2="{y:.1f}" '
            f'stroke="{c}" stroke-width="3"{d}/>'
        )

    def v(x: float, dash: bool = False):
        d = ' stroke-dasharray="10 8"' if dash else ""
        lines.append(
            f'<line x1="{x:.1f}" y1="{y0:.1f}" x2="{x:.1f}" y2="{y0 + size:.1f}" '
            f'stroke="{c}" stroke-width="3"{d}/>'
        )

    h(baseline)
    h(baseline - cap)
    h(y0 + size / 2, dash=True)
    v(x0 + size / 2, dash=True)
    margin = (1 - MAX_SYMBOL_WIDTH) / 2 * size
    v(x0 + margin, dash=True)
    v(x0 + size - margin, dash=True)
    # Bezel / lens boundary lines.
    h(y0 + inset, dash=True)
    h(y0 + size - inset, dash=True)
    v(x0 + inset, dash=True)
    v(x0 + size - inset, dash=True)
    return "".join(lines)


def symbolic(mark: Mark, faces: dict[str, Face]) -> str:
    """Letters alone, black, for menu bar template images and Linux -symbolic icons."""
    side = 16
    cap = 0.62 * side
    path, left, right = faces["Bold"].outline(mark.symbol, cap, TRACKING)
    width = right - left
    if width > side * 0.96:
        cap *= side * 0.96 / width
        path, left, right = faces["Bold"].outline(mark.symbol, cap, TRACKING)
        width = right - left
    gx = (side - width) / 2 - left
    baseline = side / 2 + cap / 2
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {side} {side}" width="{side}" height="{side}">'
        f'<path transform="translate({gx:.3f} {baseline:.3f})" d="{path}" fill="#000"/></svg>'
    )


def raster(svg: str, px: int) -> Image.Image:
    data = resvg_py.svg_to_bytes(svg_string=svg, width=px, height=px)
    return Image.open(io.BytesIO(bytes(data))).convert("RGBA")


def detail_for(px: int) -> str:
    return "small" if px <= 32 else "standard"


# Output ---------------------------------------------------------------------------------------

PNG_SIZES = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]
ICNS_SIZES = [16, 32, 64, 128, 256, 512, 1024]
# The mark in the app's own title bar is shown 16 to 20 px square (half the bar's height), so it
# is the small drawing, rasterised at twice the largest of those for HiDPI screens.
TITLE_BAR_PX = 64


def title_bar_png(mark: Mark, faces: dict[str, Face]) -> Image.Image:
    return raster(draw(mark, faces, detail="small"), TITLE_BAR_PX)


def write_app(app: dict, faces: dict[str, Face], out: Path):
    mark = mark_of(app)
    out.mkdir(parents=True, exist_ok=True)
    (out / "png").mkdir(exist_ok=True)
    # Remove retired per-size SVGs from the previous numbered-cell design if present.
    for obsolete in ("icon-corners.svg", "icon-medium.svg"):
        (out / obsolete).unlink(missing_ok=True)
    svgs = {
        "icon.svg": draw(mark, faces),
        "icon-small.svg": draw(mark, faces, detail="small"),
        "icon-macos.svg": draw(mark, faces, form="macos"),
        "symbolic.svg": symbolic(mark, faces),
    }
    if app.get("metal"):
        svgs["icon-metal.svg"] = draw(mark, faces, finish="metal")
    for name, svg in svgs.items():
        (out / name).write_text(svg + "\n", encoding="utf-8")
    images = {}
    for px in PNG_SIZES:
        images[px] = raster(draw(mark, faces, detail=detail_for(px)), px)
        images[px].save(out / "png" / f"{px}.png", optimize=True)
    title_bar_png(mark, faces).save(out / "title-bar.png", optimize=True)
    ico = [images[px] for px in ICO_SIZES]
    ico[-1].save(out / "icon.ico", sizes=[(px, px) for px in ICO_SIZES], append_images=ico[:-1])
    mac = [raster(draw(mark, faces, form="macos", detail=detail_for(px)), px) for px in ICNS_SIZES]
    mac[-1].save(out / "icon.icns", append_images=mac[:-1])
    print(f"wrote {out}")


# Sheets ---------------------------------------------------------------------------------------

DESK_DARK = (30, 30, 34)
DESK_LIGHT = (236, 236, 240)


def label_font(face: Face, px: int):
    return ImageFont.truetype(str(face.path), px)


def sheet_suite(apps, faces, out: Path):
    apps = [a for a in apps if a["slug"] != "auris-studio-family"]
    cell, pad, icon = 320, 40, 256
    width = pad * 2 + cell * len(apps)
    height = 2 * (icon + 120)
    img = Image.new("RGB", (width, height), DESK_DARK)
    draw_ = ImageDraw.Draw(img)
    draw_.rectangle([0, height // 2, width, height], fill=DESK_LIGHT)
    name_font = label_font(faces["SemiBold"], 22)
    for row, (bg, fg) in enumerate([(DESK_DARK, (235, 235, 240)), (DESK_LIGHT, (40, 40, 46))]):
        for i, app in enumerate(apps):
            mark = mark_of(app)
            x = pad + i * cell + (cell - icon) // 2
            y = row * (height // 2) + 30
            rendered = raster(draw(mark, faces), icon)
            img.paste(rendered, (x, y), rendered)
            text = app["name"]
            tw = draw_.textlength(text, font=name_font)
            draw_.text((pad + i * cell + (cell - tw) / 2, y + icon + 20), text, font=name_font, fill=fg)
    img.save(out / "app-icons-suite.png", optimize=True)


def sheet_auris(apps, faces, out: Path):
    by = {a["slug"]: a for a in apps}
    au = mark_of(by["auris-studio"])
    fam = mark_of(by["auris-studio-family"])
    items = [
        ("Au · standard", raster(draw(au, faces), 256)),
        ("Au · macOS form", raster(draw(au, faces, form="macos"), 256)),
        ("As · family form", raster(draw(fam, faces), 256)),
    ]
    sym = Image.new("RGBA", (256, 256), (0, 0, 0, 0))
    glyph = raster(symbolic(au, faces), 96)
    sym.paste(glyph, (80, 80), glyph)
    items.append(("Au · symbolic", sym))
    cell, pad = 300, 40
    width = pad * 2 + cell * len(items)
    img = Image.new("RGB", (width, 380), DESK_LIGHT)
    d = ImageDraw.Draw(img)
    f = label_font(faces["SemiBold"], 22)
    for i, (text, im) in enumerate(items):
        x = pad + i * cell + (cell - 256) // 2
        img.paste(im, (x, 30), im)
        tw = d.textlength(text, font=f)
        d.text((pad + i * cell + (cell - tw) / 2, 310), text, font=f, fill=(40, 40, 46))
    img.save(out / "app-icons-auris.png", optimize=True)


def sheet_sizes(apps, faces, out: Path):
    a = next(a for a in apps if a["slug"] == "auris-studio")
    mark = mark_of(a)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pad, gap = 40, 36
    width = pad * 2 + sum(sizes) + gap * (len(sizes) - 1)
    row = 256 + 70
    img = Image.new("RGB", (width, row * 2), DESK_DARK)
    d = ImageDraw.Draw(img)
    d.rectangle([0, row, width, row * 2], fill=DESK_LIGHT)
    f = label_font(faces["SemiBold"], 18)
    for r, fg in enumerate([(200, 200, 206), (60, 60, 66)]):
        x = pad
        for px in sizes:
            im = raster(draw(mark, faces, detail=detail_for(px)), px)
            y = r * row + 20 + (256 - px)
            img.paste(im, (x, y), im)
            text = f"{px}"
            tw = d.textlength(text, font=f)
            d.text((x + (px - tw) / 2, r * row + 20 + 256 + 12), text, font=f, fill=fg)
            x += px + gap
    img.save(out / "app-icons-sizes.png", optimize=True)


def sheet_anatomy(apps, faces, out: Path):
    a = next(a for a in apps if a["slug"] == "auris-studio")
    mark = mark_of(a)
    im = raster(draw(mark, faces, guides=True), 640)
    img = Image.new("RGB", (720, 720), DESK_LIGHT)
    img.paste(im, (40, 40), im)
    img.save(out / "app-icons-anatomy.png", optimize=True)


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--apps", type=Path, default=Path(__file__).with_name("apps.toml"))
    parser.add_argument("--out", type=Path, default=ROOT / "assets" / "app-icons")
    parser.add_argument("--sheets", type=Path, default=ROOT / "doc" / "images")
    parser.add_argument("--only", help="slug of one app to write, ship or not")
    parser.add_argument("--version", help=argparse.SUPPRESS)  # retired; kept as a no-op for older workflows
    parser.add_argument("--no-sheets", action="store_true")
    parser.add_argument(
        "--title-bar",
        type=Path,
        help="also write every app's title-bar icon to DIR/<slug>.png (the examples' marks)",
    )
    parser.add_argument("--font-dir", type=Path)
    args = parser.parse_args()

    apps = tomllib.loads(args.apps.read_text(encoding="utf-8"))["app"]
    for app in apps:
        if len(app["symbol"]) != 2 or not (app["symbol"][0].isupper() and app["symbol"][1].islower()):
            raise SystemExit(f"{app['slug']}: a symbol is one capital and one lowercase letter")
        if app["element"] not in ELEMENTS:
            raise SystemExit(f"{app['slug']}: unknown element colour {app['element']!r}")
    if args.only and not any(app["slug"] == args.only for app in apps):
        raise SystemExit(f"no app {args.only!r} in {args.apps}")
    faces = {style: Face(find_font(args.font_dir, style)) for style in ("Bold", "SemiBold")}

    for app in apps:
        if (args.only and app["slug"] == args.only) or (not args.only and app.get("ship")):
            write_app(app, faces, args.out / app["slug"])
    if args.title_bar:
        args.title_bar.mkdir(parents=True, exist_ok=True)
        for app in apps:
            if app["slug"] != "auris-studio-family":
                title_bar_png(mark_of(app), faces).save(
                    args.title_bar / f"{app['slug']}.png", optimize=True
                )
        print(f"wrote title-bar icons to {args.title_bar}")
    if not args.no_sheets:
        args.sheets.mkdir(parents=True, exist_ok=True)
        sheet_suite(apps, faces, args.sheets)
        sheet_auris(apps, faces, args.sheets)
        sheet_sizes(apps, faces, args.sheets)
        sheet_anatomy(apps, faces, args.sheets)
        print(f"wrote sheets to {args.sheets}")


if __name__ == "__main__":
    main()
