# App icons and logos

Every app built on Atelier is marked like an element in a periodic table: **two letters, a
capital and a lowercase, on a dark tile tinted in the app's element colour**, with the cell's
readings around them: the app's number top left, its version top right and its
full name along the bottom. Auris Studio is **Au**. The marks of a suite read as one family, the way
Adobe's Ps, Ai and Pr do, and each still has its own symbol and hue.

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
   - two distinctive words: the two initials (Node Editor → **Ne**, as After Effects is Ae);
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

## The cell's readings

A periodic table prints more than the symbol: the atomic number, the atomic weight and the
element's name. The mark does the same, in the glyph colour at 72 %, Inter Display SemiBold:

| Where | Reading | Rule |
| --- | --- | --- |
| Top left | **Number** | The app's place in the suite's register, assigned in the order apps are created and never reused, the way an element keeps its atomic number. Auris Studio is **1**. |
| Top right | **Version** | The release's `major.minor`, where a table puts the atomic weight: Auris Studio 0.13.0 shows **0.13**. Patch releases print the same. The icon is drawn by the release workflow at each tag (see [Release builds](#release-builds)), never bumped by hand. Operating systems cache icons (the Dock, Finder, Explorer), so an updated app can show the previous number for a while; that is accepted. |
| Bottom | **Name** | The app's full name as it is spelled everywhere else (Auris Studio), centred. |

The number and the version are drawn from 128 px up, the name from 256 px up; below that they
would be noise. A system that shows the icon at 128 px (the macOS Dock, Windows' large icons)
therefore shows the corners but not the name, and the name appears where the icon is a picture:
Finder's preview, an About window, a store page.

## Construction

All measures are fractions of the tile's side *s* (1024 in the master).

![Construction](images/app-icons-anatomy.png)

| Part | Rule |
| --- | --- |
| Tile | Superellipse, exponent 5 (continuous corners, as Glass capsules and macOS draw them). Full bleed on Windows and Linux; on macOS an 824 tile on the 1024 canvas, lifted 10 and dropping a shadow (dy 10, blur 12, 32 % black). |
| Fill | Vertical gradient of the element hue: lightness 15.5 % at the top to 8.5 % at the bottom, saturation 62 → 70 % of the seed's. The tile is always dark, in light and dark appearances alike: it is an object on the desktop, not a surface of the theme. |
| Glass | A white sheen from the top (10 % to 0 at mid-height) and a rim 1.2 % *s* wide: the hue at 34 %, its upper edge lit white (28 % fading to 0 at a third), as `colors.highlight` lights a bezel. Both are dropped at 32 px and below. |
| Letters | Inter Display Bold, kerned, tracked −2 % of the em. Capital height 0.36 *s*, 0.44 *s* at 32 px and below. Centred horizontally on their ink; the cap height is centred vertically, then lifted 1 % *s*. The pair never spans more than 0.70 *s*; a wide pair is scaled down to fit. Letters align on the baseline and cap height, never on their bounding box, so a descender (the g of Ag) hangs below. |
| Number, version | Inter Display SemiBold, capital height 0.075 *s*, on one baseline 0.205 *s* from the top; the number's ink starts 0.13 *s* from the left edge, the version's ends 0.13 *s* from the right. |
| Name | Inter Display SemiBold, capital height 0.058 *s*, baseline 0.875 *s* from the top, centred. At most 0.74 *s* wide; a long name is scaled down to fit, never wrapped or abbreviated. |
| Colour | The glyph is the element's seed, lightened until it reaches **7:1** against the top of the tile, so the pair reads at 16 px. |

## Element colours

The hues come from the backdrop palettes (`BackdropPalette` in `src/backdrop.rs`) so the icon,
the welcome screen and the app's chrome share a family.

| Element | Seed | Glyph | Tile top → bottom | Contrast |
| --- | --- | --- | --- | --- |
| gold | `#ffd36b` | `#ffd36b` | `#40310f` → `#251c07` | 8.8:1 |
| orange | `#ff8a3d` | `#ffa061` | `#40220f` → `#251307` | 7.1:1 |
| crimson | `#e8455a` | `#f2929e` | `#3b1419` → `#220a0d` | 7.2:1 |
| rose | `#ff6f91` | `#ff89a4` | `#400f1b` → `#25070e` | 7.2:1 |
| violet | `#9b6bff` | `#b794ff` | `#1f0f40` → `#100725` | 7.2:1 |
| blue | `#3f8cff` | `#7cb1ff` | `#0f2340` → `#071325` | 7.2:1 |
| cyan | `#4fd8ff` | `#4fd8ff` | `#0f3540` → `#071e25` | 7.8:1 |
| seaglass | `#9ff7e0` | `#9ff7e0` | `#133c31` → `#09231c` | 9.8:1 |
| green | `#8fe08a` | `#8fe08a` | `#1b3619` → `#0e1e0d` | 8.3:1 |
| lime | `#e6f27a` | `#e6f27a` | `#383c13` → `#202209` | 9.6:1 |
| graphite | `#b8bac2` | `#b8bac2` | `#262629` → `#151517` | 7.8:1 |

- Give neighbouring apps of a suite hues at least two rows apart in this table.
- **Never the agent gradient.** The warm-to-cool three-stop sweep (`agent_gradient`) means "the
  AI" inside every Atelier app; an icon in it would say the whole app is the agent. An app whose
  core is an assistant still picks one element colour.
- A new element colour goes into `ELEMENTS` in the tool and this table, and must pass 7:1.

## Sizes

![Sizes](images/app-icons-sizes.png)

| Size | Detail |
| --- | --- |
| 256 px and up | Full: number, version, name, sheen, rim. `icon.svg`. |
| 128 px | Number and version, no name. `icon-corners.svg`. |
| 48–64 px | No readings. `icon-medium.svg`. |
| 16–32 px | No readings, sheen or rim; letters grow to 0.44 *s*. Drawn from `icon-small.svg`, not scaled down from the master. |
| Menu bar, tray, monochrome | `symbolic.svg`: the letters alone in black on 16 × 16, cap height 0.62. Use it as a macOS template image or a Linux `-symbolic` icon; the system tints it. |

## Finishes

- **Standard** (default): the glyph colour. Every icon file, every size. Auris Studio uses only
  this.
- **Metal** (optional, `metal = true` in `apps.toml`): the letters in a chrome ramp of the element's hue (bright sky, dark horizon at the
  middle, warm ground), after the liquid-metal backdrop. Only at 256 px and up, and only where the
  mark is a hero: an About window, the welcome card, a website. Never in the dock, the taskbar or
  a file list, where it would stand out from its siblings.

## Using the mark in the app

- **Every desktop app shows its mark at the top left of its window** on Windows and Linux, the first thing in the
  title bar: `TitleBar::app_icon(IconSource::image(..))` in gpui, `img.at-title-bar__icon` in
  the web kit. It sits at the window's leading edge, before the sidebar toggle and every other control, half the bar's
  height square (16 px under Studio, 18 under Mono, 20 under Glass) with the bar's usual gap
  after it. It is the small drawing, from `title-bar.png` (gpui) or `icon-small.svg` (web).
  The mark says which app the window belongs to, so the title stays free for the document.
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
| `icon.svg`, `icon-corners.svg`, `icon-medium.svg`, `icon-small.svg` | The master (256 px and up) and its 128 px, 48–64 px and 16–32 px drawings (Linux `hicolor/scalable`, the web). |
| `icon-macos.svg`, `icon.icns` | macOS, on Apple's 824 grid (16 to 1024 px, @1x and @2x). |
| `icon.ico` | Windows: 16, 24, 32, 48, 64, 128 and 256 px, each from its own drawing. |
| `png/<size>.png` | 16 to 1024 px for Linux `hicolor/<size>x<size>/apps`, installers and stores. |
| `icon-metal.svg` | The metal finish, for hero uses only; written only with `metal = true`. |
| `symbolic.svg` | Menu bar, tray and monochrome contexts. |
| `title-bar.png` | The small drawing at 64 px, for the app's own title bar (`TitleBar::app_icon`); sharp at 16–20 px on a 2× screen. |

To add an app: give it a slug, name, symbol, the next number, its current version and an
element in `apps.toml`, set `ship = true`, run the tool and commit the folder it writes. The
committed files are what development builds use; release builds draw their own (below). The tool refuses a symbol that is
not one capital and one lowercase letter, or an element colour it does not know.

## Release builds

The version in the corner comes from the release tag, so nobody redraws icons by hand. This
repository ships a composite action, [`.github/actions/app-icon`](../.github/actions/app-icon/action.yml),
that installs the tool's pinned dependencies and Inter 4.1, then draws one app's files at a
given release. In the app's own release workflow:

```yaml
on:
  push:
    tags: ["v*"]

jobs:
  release:
    strategy:
      matrix:
        os: [macos-latest, windows-latest, ubuntu-latest]
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - id: icon
        uses: uthree/atelier/.github/actions/app-icon@main
        with:
          slug: auris-studio          # its entry in tools/app-icon/apps.toml here
          # version defaults to the tag, e.g. v0.13.0 → "0.13"
          out: target/app-icon
      # Wherever the app keeps its icons: replace the committed ones, then build and package.
      - shell: bash
        run: cp -R "${{ steps.icon.outputs.dir }}/." assets/icon/
      - run: cargo build --release --locked
```

- **Pin the action** to a tag or commit of this repository once the icons are settled, so a
  change to the guide does not reach a release unannounced.
- The app keeps the generated folder for its platform's bundling: `icon.icns` in the macOS
  bundle (`CFBundleIconFile`), `icon.ico` embedded in the Windows executable from `build.rs`
  (for example with the `winresource` crate), `png/<size>.png` and `icon.svg` installed into
  Linux `hicolor`.
- The step needs Python, which every GitHub-hosted runner has; it never runs in a local
  `cargo build`, so contributors need nothing beyond Rust. Local builds use the committed
  icons, whose version is whatever `apps.toml` last said.
- On a branch or manual run there is no tag: pass `version:` explicitly, or the tool refuses
  the branch name.
- The register (symbol, number, colour) stays in this repository's `apps.toml`, so a new app is
  added here first.

## Review checklist

- [ ] Two letters, capital then lowercase, from the distinctive word; unique in the suite.
- [ ] Legible at 16 px on light and dark desktops (check `png/16.png` at 100 %).
- [ ] An element colour from the table, not the agent gradient, distinct from its neighbours.
- [ ] Number assigned from the register, not reused.
- [ ] Name spelled as everywhere else, fitting without abbreviation.
- [ ] Generated by the tool; no hand-edited SVGs. The release workflow draws the icon from the tag.
- [ ] Every platform file present: `.icns`, `.ico`, PNGs, scalable and symbolic SVGs.
- [ ] The mark is first in the window's title bar, at its top left (`TitleBar::app_icon`).
