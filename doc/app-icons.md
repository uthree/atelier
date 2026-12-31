# App icons and logos

Every app built on Atelier is marked like an element in a periodic table: **two pure-white
letters, a capital and a lowercase, suspended in a dark optical glass lens with crossed atomic
orbit rings, framed by a vivid crystal bezel in the app's element colour**. Auris Studio is
**Au**. The mark is symbol-only — no register number, version or app name inside the tile — so
every size from a 16 px title bar to a 1024 px store icon shares one clean composition, while
the vivid bezel makes neighbouring apps easy to tell apart on a crowded taskbar or dock.

![The suite](images/app-icons-suite.png)

The marks above are drawn by [`tools/app-icon/make_icons.py`](../tools/app-icon/make_icons.py)
from [`tools/app-icon/apps.toml`](../tools/app-icon/apps.toml). Only Auris Studio is a real app;
the others mark this repository's examples to show a suite side by side. Never draw a mark by
hand: add an entry and run the tool, so every icon shares one construction.

## The symbol

1. **Two letters: one capital, one lowercase.** `Au`, never `AU`, `au` or `A`. The pair is the
   logo; the app's full name is set beside it, not inside it.
2. **Take them from the app's distinctive word.** Drop words every app could carry: Studio, App,
   Pro, Lab, Desktop, Suite, Tool. Then:
   - one distinctive word: its first two letters (Auris → **Au**, Visualizer → **Vi**,
     Atelier → **At**);
   - two distinctive words: the two initials (Node Editor → **Ne**);
   - if that collides with another app of the suite, its first letter and its next consonant
     (Plot → **Pt**), and so on along the word.
3. **Unique in the suite.** Two apps never share a symbol, even in different colours.
4. **Legible at 16 px.** Reject pairs that blur together in Inter at small sizes: `Il`, `Ii`,
   `Ij`, `Ll`, `Rn` (reads as m), `Cl` (reads as d), `Vv`, `Ww`. Reject pairs that are words in a
   desktop interface: `Ok`, `No`, `Go`, `On`, `Up`.
5. **Real elements are welcome, not required.** Au is gold, so Auris Studio takes the gold
   element colour; Ag (Agent Desktop) is silver and takes graphite. Where the symbol names an
   element, pick the colour that agrees with it.

### Auris Studio: Au or As

**Au, gold, standard finish is the mark** (decided 2026-10-27). "Auris" is the distinctive word
and "Studio" is generic, so rule 2 gives Au, and it is gold, which ties the app to the
liquid-metal welcome screen.

**As** is the *family form*, kept for the day Auris becomes a family of products (Auris Studio,
Auris Voice, …): the family's initial and the product's initial, so siblings share their capital
(As, Av, …). Switch only when a second Auris product ships, and then switch every product at
once. Both are drawn below.

![Auris Studio's mark](images/app-icons-auris.png)

## Construction

All measures are fractions of the tile's side *s* (1024 in the master).

![Construction](images/app-icons-anatomy.png)

| Part | Rule |
| --- | --- |
| Tile | Superellipse, exponent 5 (continuous corners, as Glass capsules and macOS draw them). Full bleed on Windows and Linux; on macOS an 824 tile on the 1024 canvas, lifted 10 and dropping a shadow (dy 10, blur 12, 32 % black). |
| Crystal bezel | The outer tile is filled with a vertical gradient of the element's seed colour (seed at the top to 18 % darkened at the bottom), plus a soft top sheen (22 % white fading to 0 at 42 % height; dropped at 32 px and below). Width is `0.068 s` at 48 px and up, widened to `0.084 s` at 32 px and below so the hue reads clearly in taskbars and title bars. |
| Glass lens | An inner superellipse inset by the bezel width, filled with the suite's shared dark optical glass gradient (`#1e222b` → `#101218`) and a centred radial glow of the element seed (40 % → 8 % → 0 %). The lens is always dark, in light and dark appearances alike: it is an object on the desktop, not a surface of the theme. |
| Atomic orbits | Two crossed ellipses centred in the lens (`rx = 0.352 s`, `ry = 0.161 s`, rotated −32° and +32°), stroked in the element seed (62 % / 34 % opacity), with a glowing electron dot on the upper-right arc. Dropped at 32 px and below so small sizes stay crisp. |
| Letters | Inter Display Bold, kerned, tracked −2 % of the em, in pure white (`#ffffff`). Capital height `0.37 s`, growing to `0.42 s` at 32 px and below. Centred horizontally on their ink; the cap height is centred vertically, then lifted `0.01 s`. The pair never spans more than `0.62 s`; a wide pair is scaled down to fit. Letters align on the baseline and cap height, never on their bounding box, so a descender (the g of Ag) hangs below. |

## Element colours

The hues come from the backdrop palettes (`BackdropPalette` in `src/backdrop.rs`) so the icon,
the welcome screen and the app's chrome share a family. Because the letters are pure white on the
shared dark lens, contrast is uniformly high (> 14:1) across every element colour.

| Element | Seed (bezel top / orbits) | Bezel bottom |
| --- | --- | --- |
| gold | `#ffd36b` | `#d1ad58` |
| orange | `#ff8a3d` | `#d17132` |
| crimson | `#e8455a` | `#be394a` |
| rose | `#ff6f91` | `#d15b77` |
| violet | `#9b6bff` | `#7f58d1` |
| blue | `#3f8cff` | `#3473d1` |
| cyan | `#4fd8ff` | `#41b1d1` |
| seaglass | `#9ff7e0` | `#82cab8` |
| green | `#8fe08a` | `#75b871` |
| lime | `#e6f27a` | `#bdc764` |
| graphite | `#b8bac2` | `#97999f` |

- Give neighbouring apps of a suite hues at least two rows apart in this table.
- **Never the agent gradient.** The warm-to-cool three-stop sweep (`agent_gradient`) means "the
  AI" inside every Atelier app; an icon in it would say the whole app is the agent. An app whose
  core is an assistant still picks one element colour.
- A new element colour goes into `ELEMENTS` in the tool and this table.

## Sizes

![Sizes](images/app-icons-sizes.png)

| Size | Detail |
| --- | --- |
| 48 px and up | Standard: crystal bezel (`0.068 s`), sheen, dark lens, radial glow, crossed atomic orbits, pure-white letters (`0.37 s`). `icon.svg`. |
| 16–32 px | Small: wider crystal bezel (`0.084 s`), no orbits or sheen, larger letters (`0.42 s`). Drawn from `icon-small.svg`, not scaled down from the master. |
| Menu bar, tray, monochrome | `symbolic.svg`: the letters alone in black on 16 × 16, cap height 0.62. Use it as a macOS template image or a Linux `-symbolic` icon; the system tints it. |

## Finishes

- **Standard** (default): pure-white letters. Every icon file, every size. Auris Studio uses only
  this.
- **Metal** (optional, `metal = true` in `apps.toml`): the letters in a chrome ramp of the
  element's hue (bright sky, dark horizon at the middle, warm ground), after the liquid-metal
  backdrop. Only at 256 px and up, and only where the mark is a hero: an About window, the
  welcome card, a website. Never in the dock, the taskbar or a file list, where it would stand
  out from its siblings.

## Using the mark in the app

- **Every desktop app shows its mark at the top left of its window** on Windows and Linux, the
  first thing in the title bar: `TitleBar::app_icon(IconSource::image(..))` in gpui,
  `img.at-title-bar__icon` in the web kit. It sits at the window's leading edge, before the
  sidebar toggle and every other control, half the bar's height square (16 px under Studio, 18
  under Mono, 20 under Glass) with the bar's usual gap after it. It is the small drawing, from
  `title-bar.png` (gpui) or `icon-small.svg` (web). The mark says which app the window belongs
  to, so the title stays free for the document.
- **Not on macOS.** The traffic lights hold the top-left corner, and Mac windows carry no app
  icon in their title bar: the Dock and the app's menu in the menu bar already name it. Set
  `app_icon` anyway; `TitleBar` leaves it out on macOS, and the web kit hides
  `.at-title-bar__icon` under `data-platform="mac"`, which `atelier.js` sets.
- The mark in the title bar is a picture, not a button: it takes no clicks and drags the window
  with the bar. A menu that belongs at that corner (switching the workspace, the account, the
  connected server) is a ghost button right after it, as Knowledge Garden's desktop app puts
  its Garden switcher there.
- Next to the app's name, the mark is the same height as the name's line box, spaced
  `spacing.sm` from it. Do not set the two letters as text in the UI; use the PNG or SVG.
- The welcome screen over a backdrop may show the mark on its card; the mark never sits on the
  metal or the scene itself, as the words don't.
- Do not recolour, outline, rotate, stretch, add a second line of letters, or put the mark on a
  tile of another colour.

## Making the files

```bash
pip install -r tools/app-icon/requirements.txt   # and Inter Display 4.1 (Bold, SemiBold)
python3 tools/app-icon/make_icons.py               # apps with ship = true, and these sheets
python3 tools/app-icon/make_icons.py --only node-editor --no-sheets
python3 tools/app-icon/make_icons.py --no-sheets --title-bar examples/common/app-icons
```

The last form also writes every app's `title-bar.png` as `<slug>.png` into a folder; the
examples carry their marks that way, as if they were apps of the suite.

For each app it writes `assets/app-icons/<slug>/`:

| File | Use |
| --- | --- |
| `icon.svg`, `icon-small.svg` | The standard (48 px and up) and small (16–32 px) drawings (Linux `hicolor/scalable`, the web). |
| `icon-macos.svg`, `icon.icns` | macOS, on Apple's 824 grid (16 to 1024 px, @1x and @2x). |
| `icon.ico` | Windows: 16, 24, 32, 48, 64, 128 and 256 px, each from its own drawing. |
| `png/<size>.png` | 16 to 1024 px for Linux `hicolor/<size>x<size>/apps`, installers and stores. |
| `icon-metal.svg` | The metal finish, for hero uses only; written only with `metal = true`. |
| `symbolic.svg` | Menu bar, tray and monochrome contexts. |
| `title-bar.png` | The small drawing at 64 px, for the app's own title bar (`TitleBar::app_icon`); sharp at 16–20 px on a 2× screen. |

To add an app: give it a slug, name, symbol and element in `apps.toml`, set `ship = true`, run
the tool and commit the folder it writes. The tool refuses a symbol that is not one capital and
one lowercase letter, or an element colour it does not know.

## Release builds

Because icons carry no version number, committed icons stay valid across releases. Applications
that prefer to generate fresh assets in CI can still call the composite action
[`.github/actions/app-icon`](../.github/actions/app-icon/action.yml):

```yaml
- id: icon
  uses: uthree/atelier/.github/actions/app-icon@main
  with:
    slug: auris-studio          # its entry in tools/app-icon/apps.toml here
    out: target/app-icon
```

- **Pin the action** to a tag or commit of this repository once the icons are settled, so a
  change to the guide does not reach a release unannounced.
- The app keeps the generated folder for its platform's bundling: `icon.icns` in the macOS
  bundle (`CFBundleIconFile`), `icon.ico` embedded in the Windows executable from `build.rs`
  (for example with the `winresource` crate), `png/<size>.png` and `icon.svg` installed into
  Linux `hicolor`.
- The register (symbol, colour) stays in this repository's `apps.toml`, so a new app is added
  here first.

## Review checklist

- [ ] Two letters, capital then lowercase, from the distinctive word; unique in the suite.
- [ ] Legible at 16 px on light and dark desktops (check `png/16.png` at 100 %).
- [ ] An element colour from the table, not the agent gradient, distinct from its neighbours.
- [ ] Generated by the tool; no hand-edited SVGs.
- [ ] Every platform file present: `.icns`, `.ico`, PNGs, scalable and symbolic SVGs.
- [ ] The mark is first in the window's title bar, at its top left (`TitleBar::app_icon`).
