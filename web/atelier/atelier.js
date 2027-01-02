// Atelier for the web: what the CSS can't do alone. Picking a theme, drawing icons, and the
// small behaviours of segmented controls, tabs, sliders and knobs. No framework: call `hydrate` on any
// subtree a framework renders, or use the CSS alone and wire behaviour yourself.

import { icons } from "./generated/icons.js";

export { icons };

export const DIRECTIONS = ["studio", "glass", "mono"];
export const APPEARANCES = ["light", "dark"];

/// The theme in force, as `{ direction, appearance }`.
export function theme() {
  const [direction, appearance] = (document.documentElement.dataset.theme || "glass-dark").split("-");
  return { direction, appearance };
}

/// Install a theme on the page: `setTheme({ direction: "studio" })` keeps the appearance.
/// Fires `atelier:theme` on the document.
export function setTheme({ direction, appearance } = {}) {
  const current = theme();
  const id = `${direction || current.direction}-${appearance || current.appearance}`;
  document.documentElement.dataset.theme = id;
  document.dispatchEvent(new CustomEvent("atelier:theme", { detail: id }));
  return id;
}

/// Follow the system's light or dark preference until `setTheme` names an appearance.
export function followSystemAppearance() {
  const query = matchMedia("(prefers-color-scheme: dark)");
  const apply = () => setTheme({ appearance: query.matches ? "dark" : "light" });
  apply();
  query.addEventListener("change", apply);
  return () => query.removeEventListener("change", apply);
}

/// An icon element, drawn in the current text colour.
export function icon(name, { size } = {}) {
  const span = document.createElement("span");
  span.className = "at-icon";
  span.setAttribute("aria-hidden", "true");
  span.innerHTML = icons[name] || "";
  if (size) {
    span.style.width = `${size}px`;
    span.style.height = `${size}px`;
  }
  return span;
}

/// Bring the markup under `root` to life: fill `[data-icon]` elements with their icon, make
/// segmented controls and tabs select on click and with the arrow keys, keep slider fills in
/// step with their values, and draw and turn knobs. Safe to call again on the same subtree.
export function hydrate(root = document) {
  for (const element of root.querySelectorAll("[data-shortcut]")) {
    shortcutTooltip(element, element.dataset.tooltip || element.textContent.trim(), element.dataset.shortcut);
  }
  // The back-to-playhead button floats over the view it serves; a press on it is not a press
  // on that view.
  for (const back of root.querySelectorAll(".at-back-to-playhead")) {
    if (back.dataset.atReady) continue;
    back.dataset.atReady = "1";
    for (const type of ["pointerdown", "mousedown"]) back.addEventListener(type, (event) => event.stopPropagation());
  }
  for (const element of root.querySelectorAll("[data-icon]")) {
    if (element.dataset.iconDrawn === element.dataset.icon) continue;
    element.classList.add("at-icon");
    element.setAttribute("aria-hidden", "true");
    element.innerHTML = icons[element.dataset.icon] || "";
    element.dataset.iconDrawn = element.dataset.icon;
  }
  for (const group of root.querySelectorAll(".at-segmented, .at-tabs")) {
    if (group.dataset.atReady) continue;
    group.dataset.atReady = "1";
    const attribute = group.classList.contains("at-tabs") ? "aria-selected" : "aria-pressed";
    const items = () => [...group.querySelectorAll(":scope > button")];
    const select = (chosen) => {
      for (const item of items()) item.setAttribute(attribute, String(item === chosen));
      group.dispatchEvent(
        new CustomEvent("atelier:select", {
          bubbles: true,
          detail: { index: items().indexOf(chosen), value: chosen.value || chosen.textContent.trim() },
        }),
      );
    };
    group.addEventListener("click", (event) => {
      const item = event.target.closest("button");
      if (item && item.parentElement === group) select(item);
    });
    group.addEventListener("keydown", (event) => {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
      if (!step) return;
      const list = items();
      const next = list[(list.indexOf(document.activeElement) + step + list.length) % list.length];
      next.focus();
      select(next);
      event.preventDefault();
    });
  }
  for (const slider of root.querySelectorAll("input.at-slider")) {
    const bipolar = slider.classList.contains("at-slider--bipolar");
    const fill = () => {
      const span = slider.max - slider.min || 1;
      const at = ((slider.value - slider.min) / span) * 100;
      slider.style.setProperty("--_value", `${bipolar ? Math.max(at, 50) : at}%`);
      if (bipolar) slider.style.setProperty("--_from", `${Math.min(at, 50)}%`);
    };
    fill();
    if (!slider.dataset.atReady) {
      slider.dataset.atReady = "1";
      slider.addEventListener("input", fill);
      // A double click goes back to `data-default`, or the centre for a bipolar slider.
      slider.addEventListener("dblclick", () => {
        const middle = (Number(slider.min || 0) + Number(slider.max || 100)) / 2;
        const reset = slider.dataset.default ?? (bipolar ? middle : null);
        if (reset == null) return;
        slider.value = reset;
        slider.dispatchEvent(new Event("input", { bubbles: true }));
        slider.dispatchEvent(new Event("change", { bubbles: true }));
      });
    }
  }
  for (const knob of root.querySelectorAll(".at-knob")) knobify(knob);
  for (const plan of root.querySelectorAll(".at-plan")) foldablePlan(plan);
}

/// A plan's header folds it to the step in progress, marked `.at-step--current`.
function foldablePlan(plan) {
  const steps = [...plan.querySelectorAll(".at-step")];
  for (const step of steps) step.classList.remove("at-step--current");
  const current =
    steps.find((step) => step.matches(".at-step--running, .at-step--failed")) ||
    steps.find((step) => !step.matches(".at-step--done, .at-step--skipped"));
  current?.classList.add("at-step--current");
  const header = plan.querySelector(".at-plan__header");
  if (!header || header.dataset.atReady) return;
  header.dataset.atReady = "1";
  header.setAttribute("aria-expanded", String(!plan.classList.contains("at-plan--closed")));
  header.addEventListener("click", () => {
    const open = plan.classList.toggle("at-plan--closed") === false;
    header.setAttribute("aria-expanded", String(open));
    plan.dispatchEvent(new CustomEvent("atelier:toggle", { bubbles: true, detail: { open } }));
  });
}

/// The knob's sweep: from 7:30 clockwise to 4:30, in radians from +x, y pointing down.
const SWEEP_START = 0.75 * Math.PI;
const SWEEP = 1.5 * Math.PI;
/// Pixels of drag that turn a knob through its whole range.
const TURN_TRAVEL = 200;

/// An SVG arc around (20, 20) from angle `from` to `to`.
function arc(radius, from, to) {
  if (Math.abs(to - from) < 0.001) return "";
  const at = (angle) => `${20 + radius * Math.cos(angle)} ${20 + radius * Math.sin(angle)}`;
  const large = Math.abs(to - from) > Math.PI ? 1 : 0;
  return `M ${at(from)} A ${radius} ${radius} 0 ${large} 1 ${at(to)}`;
}

/// Make a `.at-knob` turn. Its value, from 0 to 1, is `data-value`; `data-bipolar` draws the arc
/// from twelve o'clock, `data-default` is where a double click returns it (the centre for a
/// bipolar knob), `data-step` is one arrow key's worth (0.01), and `--_size` its diameter.
/// Turning it sets `knob.value` and `data-value` and fires `input` on the knob, then `change`
/// when the drag ends; set `knob.value` from script to move it.
function knobify(knob) {
  if (knob.dataset.atReady) return;
  knob.dataset.atReady = "1";
  let dial = knob.querySelector(".at-knob__dial");
  if (!dial) {
    dial = document.createElement("span");
    dial.className = "at-knob__dial";
    knob.prepend(dial);
  }
  const disabled = knob.getAttribute("aria-disabled") === "true";
  dial.setAttribute("role", "slider");
  dial.setAttribute("aria-valuemin", "0");
  dial.setAttribute("aria-valuemax", "100");
  const label = knob.querySelector(".at-knob__label");
  if (label && !dial.hasAttribute("aria-label")) dial.setAttribute("aria-label", label.textContent.trim());
  if (!disabled) dial.tabIndex = 0;
  const radius = 17;
  const body = radius - 6;
  dial.innerHTML = `<svg viewBox="0 0 40 40" aria-hidden="true">
    <path class="at-knob__track" d="${arc(radius, SWEEP_START, SWEEP_START + SWEEP)}"/>
    <path class="at-knob__ring" d="${arc(radius + 2, SWEEP_START, SWEEP_START + SWEEP)}"/>
    <path class="at-knob__value"/>
    <circle class="at-knob__body" cx="20" cy="20" r="${body}"/>
    <line class="at-knob__pointer"/>
  </svg>`;
  const valuePath = dial.querySelector(".at-knob__value");
  const pointer = dial.querySelector(".at-knob__pointer");
  const bipolar = knob.hasAttribute("data-bipolar");
  const step = Number(knob.dataset.step) || 0.01;
  let value = Math.min(1, Math.max(0, Number(knob.dataset.value) || 0));

  const draw = () => {
    const at = SWEEP_START + SWEEP * value;
    const origin = bipolar ? SWEEP_START + SWEEP / 2 : SWEEP_START;
    valuePath.setAttribute("d", arc(radius, Math.min(at, origin), Math.max(at, origin)));
    pointer.setAttribute("x1", 20 + body * 0.25 * Math.cos(at));
    pointer.setAttribute("y1", 20 + body * 0.25 * Math.sin(at));
    pointer.setAttribute("x2", 20 + body * 0.8 * Math.cos(at));
    pointer.setAttribute("y2", 20 + body * 0.8 * Math.sin(at));
    dial.setAttribute("aria-valuenow", String(Math.round(value * 100)));
    knob.dataset.value = String(value);
  };
  const set = (next, type = "input") => {
    next = Math.min(1, Math.max(0, next));
    if (next !== value) {
      value = next;
      draw();
      knob.dispatchEvent(new Event("input", { bubbles: true }));
    }
    if (type === "change") knob.dispatchEvent(new Event("change", { bubbles: true }));
  };
  Object.defineProperty(knob, "value", {
    get: () => value,
    set: (next) => {
      value = Math.min(1, Math.max(0, Number(next) || 0));
      draw();
    },
  });
  draw();
  if (disabled) return;

  dial.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const from = { x: event.clientX, y: event.clientY, value };
    dial.setPointerCapture(event.pointerId);
    dial.focus({ preventScroll: true });
    const move = (event) => set(from.value + (event.clientX - from.x - (event.clientY - from.y)) / TURN_TRAVEL);
    const up = () => {
      dial.removeEventListener("pointermove", move);
      dial.removeEventListener("pointerup", up);
      dial.removeEventListener("pointercancel", up);
      if (value !== from.value) set(value, "change");
    };
    dial.addEventListener("pointermove", move);
    dial.addEventListener("pointerup", up);
    dial.addEventListener("pointercancel", up);
    event.preventDefault();
  });
  dial.addEventListener("dblclick", () => {
    const reset = knob.dataset.default ?? (bipolar ? 0.5 : null);
    if (reset != null) set(Number(reset), "change");
  });
  dial.addEventListener("keydown", (event) => {
    const next = {
      ArrowUp: value + step,
      ArrowRight: value + step,
      ArrowDown: value - step,
      ArrowLeft: value - step,
      Home: 0,
      End: 1,
    }[event.key];
    if (next === undefined) return;
    set(next, "change");
    event.preventDefault();
  });
}

/// Tauri: make the window's chrome translucent over the desktop where the theme is, by telling
/// the page the window has vibrancy (see web/README.md for the window configuration).
export function useVibrancy(enabled = true) {
  if (enabled) document.documentElement.dataset.vibrancy = "";
  else delete document.documentElement.dataset.vibrancy;
}

// ---------------------------------------------------------------- the conversation view

/// The words a chat view draws itself, in English; pass `strings` to `chat()` to translate.
export const CHAT_STRINGS = {
  assistant: "Assistant",
  allow: "Allow",
  deny: "Deny",
  alwaysAllow: "Always allow",
  answers: { allow: "Allowed", alwaysAllow: "Always allowed", deny: "Denied" },
  jumpToLatest: "Jump to latest",
  newMessages: (count) => `${count} new`,
  usedTools: (count) => `Used ${count} tools`,
  copy: "Copy",
  send: "Send",
  pickAny: "Choose any that apply",
};

/// How close to the end, in pixels, still counts as reading the latest entry.
const TAIL_SLACK = 64;

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text != null) node.textContent = text;
  return node;
}

// ---------------------------------------------------------------- shortcuts in tooltips

const MAC = /Mac|iPhone|iPad/.test(globalThis.navigator?.platform || "");
// The stylesheet leaves out what macOS does not draw, such as the title bar's app icon.
if (MAC && globalThis.document) document.documentElement.dataset.platform = "mac";

/// A key binding as the platform writes it, the counterpart of `binding_label`: gpui's
/// notation in ("secondary-shift-s", "ctrl-k ctrl-s"), "⇧⌘S" on macOS and "Ctrl+Shift+S"
/// elsewhere out. `secondary` is ⌘ on macOS and Ctrl elsewhere.
export function shortcutLabel(binding) {
  const names = { space: "Space", enter: "Enter", escape: "Esc", backspace: "Backspace", delete: "Delete", tab: "Tab", home: "Home", end: "End", pageup: "Page Up", pagedown: "Page Down", left: "←", right: "→", up: "↑", down: "↓" };
  return binding
    .trim()
    .split(/\s+/)
    .map((stroke) => {
      const parts = stroke.split("-");
      let key = parts.pop() || "-";
      key = names[key] || key.charAt(0).toUpperCase() + key.slice(1);
      const held = new Set(parts.map((part) => (part === "secondary" ? (MAC ? "cmd" : "ctrl") : part)));
      if (MAC) {
        return [["ctrl", "⌃"], ["alt", "⌥"], ["shift", "⇧"], ["cmd", "⌘"]].filter(([name]) => held.has(name)).map(([, mark]) => mark).join("") + key;
      }
      return [["ctrl", "Ctrl"], ["alt", "Alt"], ["shift", "Shift"], ["cmd", "Super"]].filter(([name]) => held.has(name)).map(([, word]) => word).concat(key).join("+");
    })
    .join(" ");
}

/// Give `element` a tooltip that names its keys, faint after the words, as `Button::shortcut`
/// does. `keys` is gpui's notation ("secondary-d") or already written ("⌘D"); empty shows
/// none. `hydrate()` does this for every `[data-shortcut]`, using `data-tooltip` or the
/// element's own text for the words.
export function shortcutTooltip(target, words, keys) {
  target.querySelector(":scope > .at-tooltip")?.remove();
  const notation = /^[a-z0-9,.;/'=`[\]-]+( [a-z0-9,.;/'=`[\]-]+)*$/;
  const written = keys && notation.test(keys) ? shortcutLabel(keys) : keys || "";
  const tip = element("span", "at-tooltip", words);
  if (written) {
    tip.append(element("span", "at-tooltip__keys", written));
    target.setAttribute("aria-keyshortcuts", written);
  }
  tip.setAttribute("aria-hidden", "true");
  target.classList.add("at-has-tooltip");
  delete target.dataset.tooltip;
  target.append(tip);
}

// ---------------------------------------------------------------- level meters

/// Where a level in dBFS sits on a meter, the counterpart of `LevelMeter::position`: 0 at the
/// floor of −60 dB and below, 0.7 at −6 dB where green turns yellow, 0.9 at full scale where
/// yellow turns red, 1 at +6 dB.
export function meterPosition(db) {
  const scale = [[-60, 0], [-6, 0.7], [0, 0.9], [6, 1]];
  if (Number.isNaN(db) || db <= scale[0][0]) return 0;
  db = Math.min(db, scale[3][0]);
  for (let index = 1; index < scale.length; index++) {
    const [lowDb, low] = scale[index - 1];
    const [highDb, high] = scale[index];
    if (db <= highDb) return low + ((db - lowDb) / (highDb - lowDb)) * (high - low);
  }
  return 1;
}

/// Set an `.at-meter`'s level and peak (positions from 0 to 1; pass `meterPosition(db)` for dB)
/// and its clip light. Leave `peak` out for none.
export function setMeter(meter, { level = 0, peak, clipped = false } = {}) {
  meter.style.setProperty("--level", Math.min(Math.max(level, 0), 1));
  let mark = meter.querySelector(".at-meter__peak");
  if (peak == null || peak <= 0.001) mark?.remove();
  else {
    if (!mark) meter.append((mark = element("span", "at-meter__peak")));
    meter.style.setProperty("--peak", Math.min(peak, 1));
  }
  meter.toggleAttribute("data-clipped", clipped);
}

// ---------------------------------------------------------------- following a playhead

/// A colour code read back: six hex digits or the three-digit short form, with or without
/// `#`, in either case. `parseHex(" 38f ")` is `"#3388FF"`; anything else is `null`. As
/// `atelier::parse_hex`.
export function parseHex(text) {
  const digits = String(text).trim().replace(/^#/, "");
  if (/^[0-9a-f]{6}$/i.test(digits)) return `#${digits.toUpperCase()}`;
  if (/^[0-9a-f]{3}$/i.test(digits)) return `#${[...digits].map((digit) => digit + digit).join("").toUpperCase()}`;
  return null;
}

/// `#RRGGBB` as hue (degrees), saturation and value (0–1), as `atelier::Hsv`.
function hsvOf(code) {
  const number = parseInt(code.slice(1), 16);
  const [r, g, b] = [16, 8, 0].map((shift) => ((number >> shift) & 255) / 255);
  const max = Math.max(r, g, b);
  const chroma = max - Math.min(r, g, b);
  let hue = 0;
  if (chroma > 0) {
    if (max === r) hue = 60 * ((((g - b) / chroma) % 6) + 6) % 360;
    else if (max === g) hue = 60 * ((b - r) / chroma + 2);
    else hue = 60 * ((r - g) / chroma + 4);
  }
  return { hue, saturation: max ? chroma / max : 0, value: max };
}

function codeOf({ hue, saturation, value }) {
  const sector = ((hue % 360) + 360) % 360 / 60;
  const chroma = value * saturation;
  const x = chroma * (1 - Math.abs((sector % 2) - 1));
  const [r, g, b] = [[chroma, x, 0], [x, chroma, 0], [0, chroma, x], [0, x, chroma], [x, 0, chroma], [chroma, 0, x]][Math.min(5, Math.floor(sector))];
  const m = value - chroma;
  return `#${[r, g, b].map((channel) => Math.round((channel + m) * 255).toString(16).padStart(2, "0")).join("").toUpperCase()}`;
}

/// `ColorSwatch`: a button showing `color`, its code (after `label`, if given) in its title.
/// Toggle `aria-pressed` for the one in use.
export function colorSwatch(color, { label, pressed = false } = {}) {
  const swatch = element("button", "at-swatch");
  swatch.type = "button";
  swatch.style.setProperty("--_color", color);
  const code = parseHex(color) ?? color;
  swatch.title = label ? `${label} · ${code}` : code;
  swatch.setAttribute("aria-label", swatch.title);
  swatch.setAttribute("aria-pressed", String(pressed));
  return swatch;
}

/// `ColorPicker` in `root`: the colour and its code (typed, then Return), hue, saturation and
/// brightness sliders filled with what they make, and `presets` as swatches. Each change fires
/// `atelier:color` with `{ value: "#RRGGBB" }`. The hue is kept while the colour passes through
/// grey. Returns `{ value, set(code) }`.
export function colorPicker(root, { value = "#3D7BFF", presets = [], labels = {} } = {}) {
  const words = { hue: "Hue", saturation: "Saturation", brightness: "Brightness", invalid: "Not a colour code", code: "Colour code", ...labels };
  let hsv = hsvOf(parseHex(value) ?? "#000000");
  root.classList.add("at-color-picker");
  root.replaceChildren();
  const head = element("div", "at-color-picker__head");
  const preview = element("span", "at-color-picker__preview");
  const field = element("label", "at-field");
  const code = document.createElement("input");
  code.spellcheck = false;
  code.setAttribute("aria-label", words.code);
  field.append(code);
  const error = element("span", "at-color-picker__error", words.invalid);
  error.hidden = true;
  head.append(preview, field, error);
  root.append(head);
  const channels = [
    ["hue", words.hue, 360, (v) => `${Math.round(v)}°`],
    ["saturation", words.saturation, 1, (v) => `${Math.round(v * 100)}%`],
    ["value", words.brightness, 1, (v) => `${Math.round(v * 100)}%`],
  ];
  const sliders = channels.map(([key, caption, span, format]) => {
    const row = element("label", "at-color-picker__row");
    const slider = document.createElement("input");
    slider.className = "at-slider";
    slider.type = "range";
    slider.min = "0";
    slider.max = "1";
    slider.step = key === "hue" ? String(1 / 360) : "0.01";
    const readout = element("span");
    row.append(element("span", "", caption), slider, readout);
    root.append(row);
    slider.addEventListener("input", () => {
      // The hue stops just short of 360° at the end of its track, so the thumb stays there.
      hsv = { ...hsv, [key]: key === "hue" ? Math.min(Number(slider.value) * span, 359.99) : Number(slider.value) };
      draw(true);
    });
    return { key, span, format, slider, readout };
  });
  const row = element("div", "at-color-picker__presets");
  const swatches = presets.map((preset) => {
    const swatch = colorSwatch(preset);
    swatch.addEventListener("click", () => {
      hsv = hsvOf(parseHex(preset));
      draw(true);
    });
    row.append(swatch);
    return [parseHex(preset), swatch];
  });
  if (swatches.length) root.append(row);

  function draw(changed) {
    const current = codeOf(hsv);
    preview.style.setProperty("--_color", current);
    if (document.activeElement !== code) code.value = current;
    error.hidden = true;
    for (const { key, span, format, slider, readout } of sliders) {
      slider.value = String(hsv[key] / span);
      const fill = key === "hue" ? codeOf({ hue: hsv.hue, saturation: 1, value: 1 }) : current;
      slider.style.setProperty("--at-slider-fill", fill);
      slider.style.setProperty("--_value", `${(hsv[key] / span) * 100}%`);
      readout.textContent = format(hsv[key]);
    }
    for (const [preset, swatch] of swatches) swatch.setAttribute("aria-pressed", String(preset === current));
    if (changed) root.dispatchEvent(new CustomEvent("atelier:color", { bubbles: true, detail: { value: current } }));
  }
  code.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      const typed = parseHex(code.value);
      if (!typed) {
        error.hidden = false;
        return;
      }
      code.value = typed;
      if (typed !== codeOf(hsv)) {
        hsv = hsvOf(typed);
        draw(true);
      }
    } else if (event.key === "Escape") {
      code.value = codeOf(hsv);
      error.hidden = true;
    }
  });
  code.addEventListener("blur", () => {
    code.value = codeOf(hsv);
  });
  draw(false);
  return {
    get value() {
      return codeOf(hsv);
    },
    set(next) {
      const typed = parseHex(next);
      if (typed && typed !== codeOf(hsv)) hsv = hsvOf(typed);
      draw(false);
    },
  };
}

/// Whether a view that plays follows its playhead, the counterpart of `Follow`. Call
/// `update(offset, span, at, playing)` each frame with where the view starts, how much it shows
/// and where the playhead is (one unit for all three); it returns an offset to scroll to when a
/// page turn is due, otherwise `null`. Scrolling away while it plays lets go until the playhead
/// is back in view, playback starts again or `engage()` is called; a change of span is a zoom
/// and keeps following. `side(offset, span, at)` is `"before"` or `"after"` while let go and
/// out of view, for a `.at-back-to-playhead` button with that `data-side`. `hydrate` keeps a
/// press on that button from reaching the view under it.
export function follow() {
  let released = false;
  let last = null;
  let wasPlaying = false;
  const page = (span, at) => Math.max(0, at - span * 0.05);
  return {
    page,
    engage() {
      released = false;
    },
    release() {
      released = true;
    },
    get released() {
      return released;
    },
    update(offset, span, at, playing) {
      if (playing && !wasPlaying) released = false;
      wasPlaying = playing;
      if (!playing) {
        last = null;
        return null;
      }
      const before = last;
      last = [offset, span];
      if (at >= offset && at < offset + span) {
        released = false;
        return null;
      }
      if (before && before[0] !== offset && before[1] === span) released = true;
      if (released) return null;
      last = null;
      return page(span, at);
    },
    side(offset, span, at) {
      if (!released) return null;
      if (at < offset) return "before";
      if (at >= offset + span) return "after";
      return null;
    },
  };
}

// ---------------------------------------------------------------- table

/// A table of short values, the counterpart of `Table`. `columns` are `{ title, width, grow,
/// end, mono }` (a `width` in pixels fixes the column, otherwise it takes `grow` shares of what
/// is left); `rows` are `{ cells, mark, tinted, active, faint, selected }`, where `mark` is a
/// category number (`--at-category-N`), `"accent"` or `"agent"`.
///
/// A click selects a row (`atelier:row-select` with `{ index }`); a double-click on a cell, or
/// Enter on the selected row, asks for it to be edited (`atelier:cell-activate` with `{ row,
/// column, element }`, column 0 for Enter): open `inlineEdit(element, …)` over it. While the
/// table has focus, Up, Down, Home and End move the selection and keep it in view. Returns
/// `{ update(rows), select(index), cell(row, column) }`.
export function table(root, { columns = [], rows = [], empty = "" } = {}) {
  root.classList.add("at-table");
  root.tabIndex = 0;
  root.replaceChildren();
  const head = element("div", "at-table__head");
  const body = element("div", "at-table__body");
  const sizeCell = (cell, column) => {
    cell.className = `at-table__cell${column.end ? " at-table__cell--end" : ""}${column.mono ? " at-table__cell--mono" : ""}`;
    if (column.width) cell.style.flex = `0 0 ${column.width}px`;
    else if (column.grow) cell.style.flexGrow = String(column.grow);
    return cell;
  };
  for (const column of columns) head.append(sizeCell(element("span", "", column.title), column));
  root.append(head, body);
  let current = rows;
  const markColor = (mark) =>
    mark === "accent" ? "var(--at-accent)" : mark === "agent" ? "var(--at-agent)" : `var(--at-category-${mark % 8})`;
  const draw = () => {
    root.classList.toggle("at-table--marked", current.some((row) => row.mark != null));
    body.replaceChildren();
    if (!current.length && empty) body.append(element("div", "at-small at-faint", empty));
    current.forEach((row, index) => {
      const line = element("div", "at-table__row");
      line.setAttribute("aria-selected", String(Boolean(row.selected)));
      if (row.active) line.dataset.active = "";
      if (row.faint) line.dataset.faint = "";
      if (row.tinted) line.dataset.tinted = "";
      if (row.mark != null) line.style.setProperty("--_mark", markColor(row.mark));
      columns.forEach((column, columnIndex) => {
        const cell = sizeCell(element("span", "", row.cells[columnIndex] ?? ""), column);
        cell.dataset.row = String(index);
        cell.dataset.column = String(columnIndex);
        line.append(cell);
      });
      body.append(line);
    });
  };
  const cellAt = (row, column) => body.children[row]?.children[column];
  const selectedIndex = () => current.findIndex((row) => row.selected);
  const select = (index) => {
    if (!current.length) return;
    const to = Math.max(0, Math.min(index, current.length - 1));
    current = current.map((row, at) => ({ ...row, selected: at === to }));
    draw();
    body.children[to]?.scrollIntoView({ block: "nearest" });
    root.dispatchEvent(new CustomEvent("atelier:row-select", { bubbles: true, detail: { index: to } }));
  };
  const activate = (row, column) =>
    root.dispatchEvent(
      new CustomEvent("atelier:cell-activate", { bubbles: true, detail: { row, column, element: cellAt(row, column) } }),
    );
  body.addEventListener("mousedown", (event) => {
    const cell = event.target.closest(".at-table__cell");
    if (!cell) return;
    const row = Number(cell.dataset.row);
    if (event.detail >= 2) {
      // Keep the press from focusing the table over the field that opens.
      event.preventDefault();
      activate(row, Number(cell.dataset.column));
    }
    else if (selectedIndex() !== row) select(row);
  });
  root.addEventListener("keydown", (event) => {
    if (event.target !== root) return;
    const at = selectedIndex();
    const to = { ArrowUp: at < 0 ? current.length - 1 : at - 1, ArrowDown: at + 1, Home: 0, End: current.length - 1 }[event.key];
    if (to !== undefined) {
      select(to);
      event.preventDefault();
    } else if (event.key === "Enter" && at >= 0) {
      activate(at, 0);
      event.preventDefault();
    }
  });
  draw();
  return {
    update(rows) {
      current = rows;
      draw();
    },
    select,
    cell: cellAt,
  };
}

// ---------------------------------------------------------------- inline edit

// ---------------------------------------------------------------- text input

/// Grow a textarea a row per line it shows, wrapped lines included, from `minLines` to
/// `maxLines`, and scroll inside it past that: `TextInput::min_lines` and `max_lines`. The
/// browser keeps the caret in view as it moves. Returns a function that re-measures, for text
/// set from script.
export function growLines(textarea, { minLines = 1, maxLines = Infinity } = {}) {
  textarea.classList.add("at-grow");
  const fit = () => {
    const style = getComputedStyle(textarea);
    const line = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.4;
    const padding = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
    textarea.style.height = "auto";
    const rows = Math.round((textarea.scrollHeight - padding) / line);
    const shown = Math.min(Math.max(rows, minLines), Math.max(maxLines, minLines));
    textarea.style.height = `${shown * line + padding}px`;
    textarea.style.overflowY = rows > shown ? "auto" : "hidden";
  };
  textarea.addEventListener("input", fit);
  fit();
  return fit;
}

/// Hand an input's Up, Down, Tab and Escape to a list of suggestions while `isOpen()` says one
/// is open: `TextInput::set_completing`. Up and Down call `onPrevious` and `onNext` instead of
/// moving the caret, Tab calls `onAccept` instead of moving focus, and Escape calls `onDismiss`
/// instead of reaching the field's own Escape. Shift with an arrow still selects, and nothing is
/// taken while an input method composes.
export function completionKeys(input, { isOpen = () => true, onPrevious, onNext, onAccept, onDismiss } = {}) {
  input.addEventListener("keydown", (event) => {
    if (event.isComposing || event.keyCode === 229 || !isOpen()) return;
    if (event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) return;
    const handler = { ArrowUp: onPrevious, ArrowDown: onNext, Tab: onAccept, Escape: onDismiss }[event.key];
    if (!handler) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    handler();
  });
}

/// The suggestions under an input as the person types, the counterpart of `Completions`:
/// `items` are `{ label, description }` (or strings), `selected` the row the keyboard is on,
/// scrolled into view, and `rows` how many show before the list scrolls. A click calls
/// `onSelect(index)`. Focus stays in the input, so the rows are no tab stops. Call it again to
/// redraw; returns the list.
export function completions(root, { items = [], selected = null, rows = 6, empty, onSelect } = {}) {
  root.replaceChildren();
  root.classList.add("at-completions");
  root.style.setProperty("--_rows", rows);
  const list = root.appendChild(element("div", "at-completions__rows"));
  items.forEach((item, index) => {
    const { label, description } = typeof item === "string" ? { label: item } : item;
    const row = list.appendChild(element("div", "at-completion"));
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(index === selected));
    row.append(element("span", "at-completion__label", label));
    if (description) row.append(element("span", "at-completion__description", description));
    // Pressing a row must not take focus from the input.
    row.addEventListener("pointerdown", (event) => event.preventDefault());
    row.addEventListener("click", () => onSelect?.(index));
  });
  if (!items.length && empty) list.append(element("div", "at-completion at-completion--empty", empty));
  list.children[selected]?.scrollIntoView({ block: "nearest" });
  return root;
}

/// Edit `target`'s text where it is shown, the counterpart of `InlineEdit`: a field opens over
/// the label, about its size (at least `minWidth`, at most `maxWidth` pixels wide), with the
/// text selected so the first key replaces it. Return commits and Escape closes; a press
/// anywhere else commits too, unless the text is unchanged, or emptied where `allowEmpty` is not
/// set, which closes it. A `multiline` field is an area where Shift-Return breaks the line.
///
/// `onCommit(text)` may return a message to refuse the edit: the field stays open and shows it.
/// The target also receives `atelier:inline-commit` (`detail.value`) and `atelier:inline-close`.
///
/// `hint` is a faint line under the field, and `below` an element after it, usually a
/// `completions()` list; both share the error's panel, 220 to 360 pixels wide. Pass
/// `completing` (the options of `completionKeys`) so Up, Down and Tab move through the list and
/// Escape closes it rather than the field. A multi-line field grows from `minLines` to
/// `maxLines` (2 and 6) and then scrolls. A press elsewhere while an input method composes
/// does not commit. Returns `{ field, input, close }`.
export function inlineEdit(
  target,
  {
    value,
    multiline = false,
    allowEmpty = false,
    minWidth = 150,
    maxWidth = 420,
    minLines = 2,
    maxLines = 6,
    hint,
    below,
    completing,
    onCommit,
    onClose,
  } = {},
) {
  const original = value ?? target.textContent.trim();
  const previous = document.activeElement;
  const rect = target.getBoundingClientRect();
  const field = element("span", `at-field at-inline-edit${multiline ? " at-field--area" : ""}`);
  const input = document.createElement(multiline ? "textarea" : "input");
  input.value = original;
  field.append(input);
  const width = Math.min(Math.max(rect.width + 8, minWidth), maxWidth);
  const left = Math.max(8, Math.min(rect.left - 4, window.innerWidth - width - 8));
  field.style.width = `${width}px`;
  field.style.left = `${left}px`;
  (target.closest(".at-root") || document.body).append(field);
  if (multiline) growLines(input, { minLines, maxLines });
  let panel = null;
  const showPanel = () => {
    if (!panel) {
      panel = field.appendChild(element("span", "at-inline-edit__panel"));
      panel.style.minWidth = `${Math.max(width, 220)}px`;
      panel.style.maxWidth = `${Math.max(width, 360)}px`;
      panel.addEventListener("pointerdown", (event) => event.target === panel && event.preventDefault());
    }
    return panel;
  };
  if (hint) showPanel().append(element("span", "at-inline-edit__hint", hint));
  if (below) showPanel().append(below);
  if (completing) completionKeys(input, completing);
  // Centred on a one-line label; an area opens downward from the label's top.
  const height = field.getBoundingClientRect().height;
  field.style.top = `${multiline ? rect.top : rect.top + (rect.height - height) / 2}px`;
  input.focus();
  input.select();

  let done = false;
  let error = null;
  const finish = (commit) => {
    if (done) return;
    const text = input.value;
    if (commit && text !== original && (allowEmpty || text.trim())) {
      const refusal = onCommit?.(text);
      if (typeof refusal === "string" && refusal) {
        error ??= showPanel().insertBefore(element("span", "at-inline-edit__error"), panel.firstChild);
        error.textContent = refusal;
        input.focus();
        return;
      }
      target.dispatchEvent(new CustomEvent("atelier:inline-commit", { bubbles: true, detail: { value: text } }));
    } else {
      onClose?.();
      target.dispatchEvent(new CustomEvent("atelier:inline-close", { bubbles: true }));
    }
    done = true;
    document.removeEventListener("pointerdown", outside, true);
    field.remove();
    if (previous instanceof HTMLElement && document.contains(previous)) previous.focus();
  };
  let composing = false;
  input.addEventListener("compositionstart", () => (composing = true));
  input.addEventListener("compositionend", () => (composing = false));
  const outside = (event) => {
    // What an input method is still composing is not an answer yet.
    if (!field.contains(event.target) && !composing) finish(true);
  };
  document.addEventListener("pointerdown", outside, true);
  input.addEventListener("keydown", (event) => {
    // While an input method composes, Return and Escape are its own.
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === "Enter" && !(multiline && event.shiftKey)) {
      event.preventDefault();
      finish(true);
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      finish(false);
    }
  });
  return { field, input, close: () => finish(false) };
}

// ---------------------------------------------------------------- Markdown

/// Links that may be followed: the web, mail, and the page's own paths. Anything else, such as
/// `javascript:`, is drawn as plain text.
const SAFE_URL = /^(https?:|mailto:|#|\/|\.{1,2}\/|[\w.-]+(\/|$))/i;

/// Inline Markdown into `target`: `code`, **bold**, *italic*, ~~struck~~ and [links](url).
/// Text is only ever text nodes; nothing is parsed as HTML.
function inlineMarkdown(target, text) {
  let plain = "";
  const flush = () => {
    if (plain) target.append(plain);
    plain = "";
  };
  const wrap = (tag, inner) => {
    flush();
    const node = element(tag);
    inlineMarkdown(node, inner);
    target.append(node);
  };
  for (let index = 0; index < text.length; ) {
    const rest = text.slice(index);
    const before = text[index - 1] || " ";
    let match;
    if (rest[0] === "\\" && /[\\`*_~[\]()#>!|-]/.test(rest[1] || "")) {
      plain += rest[1];
      index += 2;
    } else if ((match = /^(`+)([\s\S]*?[^`])\1(?!`)/.exec(rest))) {
      flush();
      target.append(element("code", null, match[2].trim() || match[2]));
      index += match[0].length;
    } else if ((match = /^!?\[([^\]]*)\]\(\s*([^)\s]+)(?:\s+"[^"]*")?\s*\)/.exec(rest))) {
      flush();
      const safe = SAFE_URL.test(match[2]);
      const link = element(safe ? "a" : "span");
      if (safe) {
        link.href = match[2];
        link.target = "_blank";
        link.rel = "noreferrer";
      }
      inlineMarkdown(link, match[1] || match[2]);
      target.append(link);
      index += match[0].length;
    } else if ((match = /^(\*\*|__)(?=\S)([\s\S]*?\S)\1/.exec(rest)) && (match[1] === "**" || !/\w/.test(before))) {
      wrap("strong", match[2]);
      index += match[0].length;
    } else if ((match = /^~~(?=\S)([\s\S]*?\S)~~/.exec(rest))) {
      wrap("del", match[1]);
      index += match[0].length;
    } else if ((match = /^([*_])(?=\S)([\s\S]*?\S)\1(?!\1)/.exec(rest)) && (match[1] === "*" || !/\w/.test(before))) {
      wrap("em", match[2]);
      index += match[0].length;
    } else {
      plain += rest[0];
      index += 1;
    }
  }
  flush();
}

const FENCE = /^\s*(`{3,}|~{3,})\s*([^\s`]*)/;
const HEADING = /^\s{0,3}(#{1,6})\s+(.*?)\s*#*\s*$/;
const RULE = /^\s{0,3}([-*_])(\s*\1){2,}\s*$/;
const QUOTE = /^\s{0,3}>\s?/;
const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/;
const TABLE_RULE = /^\s*\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$/;
const cells = (line) => line.trim().replace(/^\|/, "").replace(/\|$/, "").split(/(?<!\\)\|/).map((cell) => cell.trim());
const startsBlock = (line, next) =>
  FENCE.test(line) || HEADING.test(line) || RULE.test(line) || QUOTE.test(line) || ITEM.test(line) || (line.includes("|") && TABLE_RULE.test(next || ""));

function codeBlock(language, code, words) {
  const block = element("div", "at-markdown__code");
  const header = element("div", "at-markdown__code-header");
  header.append(element("span", null, language || ""));
  header.append(copyButton(() => code, words));
  block.append(header, element("pre", null, code));
  return block;
}

function markdownBlocks(target, lines, words) {
  for (let index = 0; index < lines.length; ) {
    const line = lines[index];
    let match;
    if (!line.trim()) {
      index += 1;
    } else if ((match = FENCE.exec(line))) {
      const code = [];
      const indent = line.length - line.trimStart().length;
      while (++index < lines.length && !lines[index].trimStart().startsWith(match[1])) code.push(lines[index].slice(Math.min(indent, lines[index].length - lines[index].trimStart().length)));
      index += 1;
      target.append(codeBlock(match[2], code.join("\n"), words));
    } else if ((match = HEADING.exec(line))) {
      const heading = element(`h${match[1].length}`);
      inlineMarkdown(heading, match[2]);
      target.append(heading);
      index += 1;
    } else if (RULE.test(line)) {
      target.append(element("hr"));
      index += 1;
    } else if (QUOTE.test(line)) {
      const quoted = [];
      while (index < lines.length && lines[index].trim() && (QUOTE.test(lines[index]) || !startsBlock(lines[index]))) quoted.push(lines[index++].replace(QUOTE, ""));
      const quote = element("blockquote");
      markdownBlocks(quote, quoted, words);
      target.append(quote);
    } else if (line.includes("|") && TABLE_RULE.test(lines[index + 1] || "")) {
      const table = element("table");
      const head = element("tr");
      for (const cell of cells(line)) inlineMarkdown(head.appendChild(element("th")), cell);
      table.append(element("thead"));
      table.firstChild.append(head);
      const body = element("tbody");
      index += 2;
      while (index < lines.length && lines[index].includes("|") && lines[index].trim()) {
        const row = element("tr");
        for (const cell of cells(lines[index++])) inlineMarkdown(row.appendChild(element("td")), cell);
        body.append(row);
      }
      table.append(body);
      target.append(table);
    } else if ((match = ITEM.exec(line))) {
      const indent = match[1].length;
      const ordered = /\d/.test(match[2]);
      const list = element(ordered ? "ol" : "ul");
      if (ordered && parseInt(match[2], 10) !== 1) list.start = parseInt(match[2], 10);
      while (index < lines.length) {
        const item = ITEM.exec(lines[index]);
        if (!item || item[1].length !== indent || /\d/.test(item[2]) !== ordered) break;
        const body = [item[3]];
        const inset = item[1].length + item[2].length + 1;
        index += 1;
        while (index < lines.length) {
          const next = lines[index];
          const depth = next.length - next.trimStart().length;
          if (next.trim() && depth <= indent) break;
          if (!next.trim() && !(lines[index + 1] || "").startsWith(" ".repeat(indent + 1))) break;
          body.push(next.slice(Math.min(inset, depth)));
          index += 1;
        }
        const entry = element("li");
        const task = /^\[([ xX])\]\s+/.exec(body[0]);
        if (task) {
          body[0] = body[0].slice(task[0].length);
          entry.className = "at-markdown__task";
          const box = element("span", "at-markdown__box");
          if (task[1] !== " ") {
            entry.classList.add("is-done");
            box.append(icon("check", { size: 10 }));
          }
          entry.append(box);
        }
        const content = element("div");
        markdownBlocks(content, body, words);
        // A tight item's one paragraph reads as the item itself.
        if (content.children.length === 1 && content.firstChild.tagName === "P") entry.append(...content.firstChild.childNodes);
        else entry.append(...content.childNodes);
        list.append(entry);
        while (index < lines.length && !lines[index].trim()) index += 1;
      }
      target.append(list);
    } else {
      const paragraph = [];
      while (index < lines.length && lines[index].trim() && !(paragraph.length && startsBlock(lines[index], lines[index + 1]))) paragraph.push(lines[index++].trim());
      const node = element("p");
      inlineMarkdown(node, paragraph.join(" "));
      target.append(node);
    }
  }
}

/// Draw `text` as Markdown into `target`, as `Markdown` does in gpui: paragraphs, headings,
/// bullet, numbered and task lists (nested), quotes, fenced code with a copy button, tables,
/// rules, **bold**, *italic*, ~~struck~~, `code` and links. Raw HTML stays text, and only
/// web, mail and relative links are followed.
export function markdown(target, text, { labels = {} } = {}) {
  target.classList.add("at-markdown");
  target.replaceChildren();
  markdownBlocks(target, String(text).replace(/\r\n?/g, "\n").split("\n"), { copy: "Copy", ...labels });
  return target;
}

function prose(target, text, words) {
  markdown(target, text, { labels: words });
}

function copyButton(text, strings) {
  const button = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
  button.dataset.tooltip = strings.copy;
  button.append(icon("copy"));
  button.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(text());
      button.replaceChildren(icon("check"));
      setTimeout(() => button.replaceChildren(icon("copy")), 1500);
    } catch {
      // A page without clipboard access keeps its button as it was.
    }
  });
  return button;
}

/// Turn `root` (an empty element) into the conversation view `ChatView` is in gpui: it keeps the
/// entries, follows the end while the person is there, counts what arrives while they read
/// further up on a "jump to latest" button, groups consecutive tool calls, and fires
/// `atelier:decided` with `{ id, decision }` ("allow", "alwaysAllow" or "deny") when an approval
/// is answered.
///
/// With `{ openAttachments: true }` a user entry's attachment chips are buttons that fire
/// `atelier:open-attachment` with `{ id, index, label }`, as `ChatView::open_attachments` does.
///
/// Entries are plain objects with a `kind`: `user` (`text`, `attachments`: labels, or `{ label,
/// icon }` for another kind than a file), `assistant` (`text`,
/// `meta`, `streaming`), `reasoning` (`summary`, `text`), `tool` (`name`, `summary`, `state`:
/// "running" | "succeeded" | "failed" | "awaiting", `detail`, `icon`), `approval` (`title`,
/// `body`, `allowLabel`, `destructive`, `offerAlways`), `choices` (`question`, `options`,
/// `multiple`; answering fires `atelier:chose` with `{ id, picked }`, and a message sent after
/// it closes it), `status`, `error` (`text`) or `custom` (`element`). Answers are drawn as
/// Markdown. `{ panel: true }` fits it to a side panel; without, it is a centred column.
export function chat(root, { panel = false, logo = null, strings = {}, openAttachments = false } = {}) {
  const words = { ...CHAT_STRINGS, ...strings };
  root.classList.add("at-chat");
  root.classList.toggle("at-chat--panel", panel);
  const scroll = element("div", "at-chat__scroll");
  const transcript = element("div", "at-transcript");
  scroll.append(transcript);
  const jump = element("button", "at-button at-button--sm at-chat__jump");
  jump.hidden = true;
  root.replaceChildren(scroll, jump);

  const entries = new Map();
  let nextId = 0;
  let unread = 0;
  let following = true;

  const remaining = () => scroll.scrollHeight - scroll.clientHeight - scroll.scrollTop;
  const atTail = () => remaining() <= (following ? TAIL_SLACK : 1);
  const showJump = () => {
    jump.hidden = atTail() || entries.size === 0;
    jump.replaceChildren(icon("chevron-down"), unread ? words.newMessages(unread) : words.jumpToLatest);
  };
  // Run a change, then follow the end if the person was there, else count a new entry.
  const change = (apply, counts) => {
    const follow = atTail();
    const result = apply();
    following = follow;
    if (follow) {
      unread = 0;
      scroll.scrollTop = scroll.scrollHeight;
    } else if (counts) {
      unread += 1;
    }
    showJump();
    return result;
  };
  const jumpToLatest = () => {
    following = true;
    unread = 0;
    scroll.scrollTop = scroll.scrollHeight;
    showJump();
  };
  jump.addEventListener("click", jumpToLatest);
  // A view that was hidden, resized or grew from below keeps showing its end while followed.
  const keep = new ResizeObserver(() => {
    if (following) scroll.scrollTop = scroll.scrollHeight;
    showJump();
  });
  keep.observe(scroll);
  keep.observe(transcript);
  scroll.addEventListener("scroll", () => {
    following = atTail();
    if (following) unread = 0;
    showJump();
  });

  const avatar = () => {
    const mark = element("span", "at-avatar at-avatar--agent");
    if (logo) mark.append(icon(logo));
    return mark;
  };

  const draw = (entry) => {
    switch (entry.kind) {
      case "user": {
        const node = element("div", "at-message at-message--user");
        (entry.attachments || []).forEach((attachment, index) => {
          const { label, icon: kind = "file" } = typeof attachment === "string" ? { label: attachment } : attachment;
          const chip = element(openAttachments ? "button" : "span", "at-context-chip");
          chip.append(icon(kind), label);
          if (openAttachments) {
            chip.type = "button";
            chip.addEventListener("click", () =>
              root.dispatchEvent(new CustomEvent("atelier:open-attachment", { bubbles: true, detail: { id: entry.id, index, label } })),
            );
          }
          node.append(chip);
        });
        const actions = element("div", "at-message__actions");
        actions.append(copyButton(() => entry.text, words));
        node.append(element("div", "at-user-message", entry.text), actions);
        return { node };
      }
      case "assistant": {
        const node = element("div", "at-assistant-message");
        const header = element("div", "at-assistant-message__header");
        header.append(avatar(), element("strong", null, words.assistant));
        const meta = element("span", "at-faint", entry.meta || "");
        header.append(meta);
        const body = element("div", "at-assistant-message__body");
        const actions = element("div", "at-message__actions");
        actions.append(copyButton(() => entry.text, words));
        node.append(header, body, actions);
        const refresh = () => {
          prose(body, entry.text || "", words);
          if (entry.streaming) {
            (body.lastElementChild || body).append(element("span", "at-assistant-message__caret"));
          }
          actions.hidden = Boolean(entry.streaming);
          meta.textContent = entry.meta || "";
        };
        refresh();
        return { node, refresh };
      }
      case "reasoning": {
        const node = element("div", "at-stack");
        const summary = element("span", "at-thought");
        summary.tabIndex = 0;
        summary.append(icon("brain"), entry.summary, icon("chevron-right"));
        const text = element("div", "at-thought__text");
        text.hidden = true;
        const toggle = () => (text.hidden = !text.hidden);
        summary.addEventListener("click", toggle);
        summary.addEventListener("keydown", (event) => {
          if (event.key === "Enter" || event.key === " ") toggle(), event.preventDefault();
        });
        node.append(summary, text);
        const refresh = () => (text.textContent = entry.text || "");
        refresh();
        return { node, refresh };
      }
      case "tool": {
        const node = document.createDocumentFragment();
        const row = element("div", "at-tool-call");
        const detail = element("div", "at-tool-call__detail");
        detail.hidden = true;
        row.addEventListener("click", () => {
          if (entry.detail) row.setAttribute("aria-expanded", String((detail.hidden = !detail.hidden) === false));
        });
        const refresh = () => {
          const mark = {
            running: () => element("span", "at-spinner"),
            succeeded: () => Object.assign(icon("check"), { className: "at-icon at-tool-call__done" }),
            failed: () => Object.assign(icon("close"), { className: "at-icon at-tool-call__failed" }),
            awaiting: () => Object.assign(icon("alert"), { className: "at-icon at-tool-call__waiting" }),
          }[entry.state || "running"]();
          row.replaceChildren(
            icon(entry.icon || "wrench"),
            element("span", "at-tool-call__summary", entry.summary),
            element("span", "at-tool-call__name", entry.name),
            mark,
          );
          if (entry.detail) row.setAttribute("aria-expanded", String(!detail.hidden));
          row.dataset.state = entry.state || "running";
          detail.textContent = entry.detail || "";
        };
        refresh();
        node.append(row, detail);
        return { node, parts: [row, detail], refresh };
      }
      case "approval": {
        const node = element("div", "at-approval");
        const refresh = () => {
          if (entry.answer) {
            node.className = `at-approval at-approval--answered${entry.answer === "deny" ? " at-approval--denied" : ""}`;
            node.replaceChildren(
              icon(entry.answer === "deny" ? "close" : "check"),
              element("strong", null, words.answers[entry.answer]),
              element("span", null, entry.title),
            );
            return;
          }
          const title = element("strong");
          const alert = icon("alert");
          alert.style.color = "var(--at-warning)";
          title.append(alert, " ", entry.title);
          const actions = element("div", "at-approval__actions");
          const button = (label, decision, style) => {
            const b = element("button", `at-button at-button--sm ${style}`, label);
            b.addEventListener("click", () => answer(entry.id, decision, true));
            return b;
          };
          if (entry.offerAlways) actions.append(button(words.alwaysAllow, "alwaysAllow", "at-button--ghost"));
          actions.append(element("span", "at-spacer"), button(words.deny, "deny", ""));
          actions.append(button(entry.allowLabel || words.allow, "allow", entry.destructive ? "at-button--danger" : "at-button--primary"));
          node.replaceChildren(title);
          if (entry.body) node.append(element("span", "at-small at-muted", entry.body));
          node.append(actions);
        };
        refresh();
        return { node, refresh };
      }
      case "choices": {
        const node = element("div");
        const refresh = () => {
          node.replaceChildren();
          const card = element("div");
          choiceCard(card, {
            question: entry.question,
            options: entry.options,
            multiple: entry.multiple,
            picked: entry.picked || [],
            answered: Boolean(entry.answered || entry.passed),
            labels: { send: words.send, pickAny: words.pickAny },
          });
          card.addEventListener("atelier:choose", (event) => {
            event.stopPropagation();
            entry.picked = event.detail.picked;
            entry.answered = true;
            root.dispatchEvent(new CustomEvent("atelier:chose", { bubbles: true, detail: { id: entry.id, picked: entry.picked } }));
          });
          node.append(card);
        };
        refresh();
        return { node, refresh };
      }
      case "status":
      case "error": {
        const node = element("div", `at-notice${entry.kind === "error" ? " at-notice--error" : ""}`);
        if (entry.kind === "error") node.append(icon("alert"));
        node.append(entry.text);
        return { node };
      }
      default:
        return { node: entry.element || element("div") };
    }
  };

  // Consecutive tool calls share one group; its title counts them and opens it. A group starts
  // closed, showing only the calls still running or waiting for the person, as it does in gpui.
  const toolGroup = () => {
    const last = transcript.lastElementChild;
    if (last && last.classList.contains("at-tool-group")) return last;
    const group = element("div", "at-tool-group");
    const title = element("div", "at-tool-group__title");
    title.tabIndex = 0;
    title.setAttribute("role", "button");
    title.setAttribute("aria-expanded", "false");
    title.append(element("span", "at-tool-group__label"), icon("chevron-right"));
    const toggle = () => {
      const open = group.dataset.open !== "true";
      group.dataset.open = String(open);
      title.setAttribute("aria-expanded", String(open));
    };
    title.addEventListener("click", toggle);
    title.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") toggle(), event.preventDefault();
    });
    group.append(title);
    transcript.append(group);
    return group;
  };
  const retitle = (group) => {
    if (!group) return;
    const count = group.querySelectorAll(":scope > .at-tool-call").length;
    group.firstElementChild.firstElementChild.textContent = words.usedTools(count);
    // A lone call stands on its own, unframed, as it does in gpui.
    group.classList.toggle("at-tool-group--single", count < 2);
  };

  const push = (input) => change(() => {
    // A message sent past an open question answers it in other words: it takes no more picks.
    if (input.kind === "user") {
      for (const held of entries.values()) {
        if (held.entry.kind === "choices" && !held.entry.answered && !held.entry.passed) {
          held.entry.passed = true;
          held.refresh?.();
        }
      }
    }
    const id = nextId++;
    const entry = { ...input, id };
    const drawn = draw(entry);
    const parts = drawn.parts || [drawn.node];
    if (entry.kind === "tool") {
      const group = toolGroup();
      group.append(drawn.node);
      retitle(group);
      entry.group = group;
    } else {
      transcript.append(drawn.node);
    }
    hydrate(transcript);
    entries.set(id, { entry, parts, refresh: drawn.refresh });
    return id;
  }, true);

  const update = (id, changeEntry) => {
    const held = entries.get(id);
    if (!held) return false;
    change(() => {
      changeEntry(held.entry);
      held.refresh?.();
    }, false);
    return true;
  };

  function answer(id, decision, fromClick = false) {
    update(id, (entry) => (entry.answer = decision));
    if (fromClick) root.dispatchEvent(new CustomEvent("atelier:decided", { bubbles: true, detail: { id, decision } }));
  }

  return {
    push,
    update,
    append: (id, delta) =>
      update(id, (entry) => {
        if (entry.kind === "tool") entry.detail = (entry.detail || "") + delta;
        else entry.text = (entry.text || "") + delta;
      }),
    finish: (id) => update(id, (entry) => (entry.streaming = false)),
    setToolState: (id, state) => update(id, (entry) => (entry.state = state)),
    answer: (id, decision) => answer(id, decision),
    remove(id) {
      const held = entries.get(id);
      if (!held) return;
      for (const part of held.parts) part.remove();
      if (held.entry.group) {
        if (!held.entry.group.querySelector(".at-tool-call")) held.entry.group.remove();
        else retitle(held.entry.group);
      }
      entries.delete(id);
      showJump();
    },
    clear() {
      entries.clear();
      transcript.replaceChildren();
      jumpToLatest();
    },
    jumpToLatest,
    get awaitingApproval() {
      return [...entries.values()].some(({ entry }) => entry.kind === "approval" && !entry.answer);
    },
    get unread() {
      return unread;
    },
    entries: () => [...entries.values()].map(({ entry }) => entry),
  };
}

// ---------------------------------------------------------------- dialogs and approvals

/// Open a modal dialog over the page, as `Dialog` is in gpui, and resolve with the `value` of the
/// action pressed, or `null` on Escape. `actions` run from the safe choice to the one the dialog
/// exists for: `[{ label, value, variant: "primary" | "danger" | "ghost", leading, focus }]`;
/// the one marked `focus` (else the first) takes focus. `content` is any extra element.
///
/// `items: [{ text, detail, tone }]` lists lines under the body in a list that scrolls, as
/// `Dialog::item` does. `field: { label, value, placeholder, check(text) }` puts a labelled text
/// field under them that takes focus; an action other than a leading one or a `value` of `null`
/// first asks `check`, and while it returns an error message the dialog stays open and shows it
/// under the field (`Dialog::error`). With a field the dialog resolves with `{ value, text }`.
export function openDialog({ title, body, icon: iconName, tone = "warning", content, items = [], field, actions = [] }) {
  const dialog = element("dialog", "at-dialog");
  const heading = element("h2", "at-dialog__title");
  if (iconName) {
    const mark = icon(iconName);
    mark.style.color = `var(--at-${tone})`;
    heading.append(mark);
  }
  heading.append(title);
  dialog.append(heading);
  const scroll = element("div", "at-dialog__scroll at-scroll");
  if (body) scroll.append(element("p", "at-dialog__body", body));
  if (items.length) {
    const list = element("ul", "at-dialog__list");
    for (const item of items) {
      const { text, detail, tone: lineTone = "neutral" } = typeof item === "string" ? { text: item } : item;
      const line = element("li", "at-dialog__item");
      line.dataset.tone = lineTone;
      const words = element("div", "at-dialog__item-text", text);
      if (detail) words.append(element("small", "at-dialog__item-detail", detail));
      line.append(words);
      list.append(line);
    }
    scroll.append(list);
  }
  let input;
  let fieldError;
  if (field) {
    const wrap = element("div", "at-form-field");
    const id = `at-dialog-field-${Math.random().toString(36).slice(2)}`;
    const label = element("label", "", field.label);
    label.htmlFor = id;
    const box = element("div", "at-field");
    input = element("input");
    Object.assign(input, { id, type: "text", value: field.value || "", placeholder: field.placeholder || "" });
    box.append(input);
    fieldError = element("div", "at-form-field__error");
    fieldError.hidden = true;
    wrap.append(label, box, fieldError);
    scroll.append(wrap);
  }
  if (content) scroll.append(content);
  if (scroll.childNodes.length) dialog.append(scroll);
  const footer = element("div", "at-dialog__footer");
  const leading = actions.filter((action) => action.leading);
  const trailing = actions.filter((action) => !action.leading);
  const buttons = [];
  const button = (action) => {
    const variant = action.variant ? ` at-button--${action.variant}` : "";
    const b = element("button", `at-button${variant}`, action.label);
    b.disabled = Boolean(action.disabled);
    b.addEventListener("click", () => {
      if (input && !action.leading && action.value != null) {
        const problem = field.check?.(input.value);
        if (problem) {
          fieldError.replaceChildren(icon("alert"), problem);
          fieldError.hidden = false;
          input.setAttribute("aria-invalid", "true");
          input.focus();
          return;
        }
      }
      dialog.close(String(buttons.indexOf(b)));
    });
    buttons.push(b);
    return { b, action };
  };
  const made = [...leading.map(button), ...trailing.map(button)];
  footer.append(...made.slice(0, leading.length).map(({ b }) => b), element("span", "at-spacer"));
  footer.append(...made.slice(leading.length).map(({ b }) => b));
  if (actions.length) dialog.append(footer);
  document.body.append(dialog);
  dialog.showModal();
  const first = made.find(({ action }) => action.focus) || made.find(({ b }) => !b.disabled);
  if (input) {
    input.focus();
    input.select();
    // Return answers with the action the dialog exists for, the last one.
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.isComposing) {
        event.preventDefault();
        made.at(-1)?.b.click();
      }
    });
    input.addEventListener("input", () => {
      fieldError.hidden = true;
      input.removeAttribute("aria-invalid");
    });
  } else first?.b.focus();
  // A press on the scrim, outside the card, dismisses like Escape.
  dialog.addEventListener("mousedown", (event) => {
    if (event.target === dialog) {
      const box = dialog.getBoundingClientRect();
      const inside = event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
      if (!inside) dialog.close("");
    }
  });
  return new Promise((resolve) => {
    dialog.addEventListener("close", () => {
      const index = dialog.returnValue === "" ? -1 : Number(dialog.returnValue);
      dialog.remove();
      const value = index >= 0 ? made[index].action.value : null;
      resolve(input ? { value, text: input.value } : value);
    });
  });
}

/// An approval as a modal dialog, as `ApprovalDialog` is in gpui: resolves with "allow",
/// "alwaysAllow" or "deny". Deny takes focus, and Escape or a press outside denies. With
/// `reviewing: true` only Deny can be pressed while an automatic reviewer decides.
export async function approvalDialog({ title, body, command, detail, allowLabel, destructive = false, offerAlways = false, reviewing = false, strings = {} }) {
  const words = { ...CHAT_STRINGS, reviewing: "Reviewing…", ...strings };
  const content = document.createDocumentFragment();
  if (command) content.append(element("pre", "at-code", `$ ${command}`));
  if (detail) content.append(detail);
  if (reviewing) {
    const note = element("div", "at-dialog__reviewing");
    note.append(element("span", "at-spinner"), words.reviewing);
    content.append(note);
  }
  const actions = [];
  if (offerAlways) actions.push({ label: words.alwaysAllow, value: "alwaysAllow", variant: "ghost", leading: true, disabled: reviewing });
  actions.push({ label: words.deny, value: "deny", focus: true });
  actions.push({ label: allowLabel || words.allow, value: "allow", variant: destructive ? "danger" : "primary", disabled: reviewing });
  const decision = await openDialog({ title, body, icon: "alert", tone: destructive ? "danger" : "warning", content, actions });
  return decision || "deny";
}

/// The permission modes, from the most careful to the least, as `PermissionMode` in gpui.
export const PERMISSION_MODES = {
  plan: { label: "Plan only", detail: "Reads and proposes. Changes nothing.", icon: "eye" },
  ask: { label: "Ask before changes", detail: "Asks before every edit and command.", icon: "user" },
  acceptEdits: { label: "Accept edits", detail: "Edits files without asking. Asks before commands.", icon: "file" },
  autoReview: { label: "Auto-review", detail: "A reviewer model answers each request. Unsure ones come to you.", icon: "sparkles" },
  bypass: { label: "Bypass approvals", detail: "Runs everything without asking. Use only in a sandbox.", icon: "alert", warns: true },
};

/// Turn `root` (an empty element) into the permission picker `PermissionPicker` is in gpui: a
/// small button showing the mode, opening a menu of `modes` upwards. Fires `atelier:permission`
/// with `{ mode }` on a pick. A mode that `warns` keeps the button in the danger colour. Pass
/// `labels` to translate: `{ heading, plan: { label, detail }, … }`.
export function permissionPicker(root, { mode = "ask", modes = Object.keys(PERMISSION_MODES), labels = {} } = {}) {
  const info = (id) => ({ ...PERMISSION_MODES[id], ...labels[id] });
  root.classList.add("at-permission");
  const button = element("button", "at-permission__button");
  button.type = "button";
  button.setAttribute("aria-haspopup", "menu");
  const menu = element("div", "at-menu");
  menu.setAttribute("role", "menu");
  menu.hidden = true;
  root.replaceChildren(menu, button);
  const draw = () => {
    const current = info(mode);
    root.classList.toggle("at-permission--warns", Boolean(current.warns));
    button.replaceChildren(icon(current.icon), current.label, icon("chevron-down"));
    button.setAttribute("aria-expanded", String(!menu.hidden));
    menu.replaceChildren(element("div", "at-caption", labels.heading || "Permissions"));
    for (const id of modes) {
      const option = info(id);
      const item = element("button", `at-menu-item at-menu-item--described${option.warns ? " at-menu-item--danger" : ""}`);
      item.setAttribute("role", "menuitemradio");
      item.setAttribute("aria-checked", String(id === mode));
      const check = element("span", "at-menu-item__check");
      if (id === mode) check.append(icon("check"));
      const text = element("span", "at-menu-item__text");
      text.append(element("span", null, option.label), element("span", "at-menu-item__description", option.detail));
      item.append(check, icon(option.icon), text);
      item.addEventListener("click", () => {
        mode = id;
        close();
        root.dispatchEvent(new CustomEvent("atelier:permission", { bubbles: true, detail: { mode } }));
      });
      menu.append(item);
    }
  };
  const close = () => {
    menu.hidden = true;
    draw();
  };
  button.addEventListener("click", () => {
    menu.hidden = !menu.hidden;
    draw();
    if (!menu.hidden) menu.querySelector('[aria-checked="true"]')?.focus();
  });
  root.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !menu.hidden) {
      close();
      button.focus();
      event.stopPropagation();
    }
  });
  document.addEventListener("mousedown", (event) => {
    if (!menu.hidden && !root.contains(event.target)) close();
  });
  draw();
  return {
    get mode() {
      return mode;
    },
    set mode(value) {
      mode = value;
      draw();
    },
  };
}

/// A running turn's phases, as `agent::AgentPhase` names them.
export const AGENT_PHASES = {
  waiting: "Waiting",
  reading: "Reading",
  thinking: "Thinking",
  writing: "Writing",
  tool: "Running",
  approval: "Needs approval",
  compacting: "Compacting",
  reviewing: "Reviewing",
};

/// "12 s", "1:05", "1:02:05", as `AgentActivity` writes elapsed time.
function formatElapsed(seconds) {
  seconds = Math.floor(seconds);
  const pad = (n) => String(n).padStart(2, "0");
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)}:${pad(seconds % 60)}`;
  return `${Math.floor(seconds / 3600)}:${pad(Math.floor(seconds / 60) % 60)}:${pad(seconds % 60)}`;
}

/// "820", "1.2k", "34k", "1.5M".
function formatCount(count) {
  if (count < 1000) return String(count);
  if (count < 10000) return `${(count / 1000).toFixed(1)}k`;
  if (count < 1000000) return `${Math.floor(count / 1000)}k`;
  return `${(count / 1000000).toFixed(1)}M`;
}

/// `agent::AgentActivity`: draw what a running turn is doing into `root`. Call again with new
/// figures as they come; every one but `phase` is optional. `elapsed` is in seconds,
/// `context` and `progress` are 0–1.
export function activity(root, { phase = "waiting", detail, progress, elapsed, rate, tokens, context, labels = {} } = {}) {
  const approval = phase === "approval";
  root.className = `at-activity${approval ? " at-activity--approval" : ""}`;
  root.replaceChildren();
  const lead = element("span", "at-activity__phase");
  lead.append(approval ? element("span", "at-status-dot at-status-dot--warning") : element("span", "at-spinner"));
  let label = labels[phase] || AGENT_PHASES[phase] || phase;
  if (progress != null) label += ` ${Math.round(progress * 100)} %`;
  lead.append(label);
  root.append(lead, element("span", "at-activity__detail", detail || ""));
  if (tokens != null) root.append(element("span", "at-activity__figure", `${formatCount(tokens)} tok`));
  if (rate != null) root.append(element("span", "at-activity__figure", `${Math.round(rate)} tok/s`));
  if (elapsed != null) root.append(element("span", "at-activity__figure", formatElapsed(elapsed)));
  if (context != null) {
    const tone = context >= 0.95 ? " at-activity__context--danger" : context >= 0.8 ? " at-activity__context--warning" : "";
    const gauge = element("span", `at-activity__context${tone}`);
    gauge.style.setProperty("--value", String(context));
    gauge.append(element("span", "at-activity__figure", `${Math.round(context * 100)} %`));
    root.append(gauge);
  }
  return root;
}

/// `agent::PlanView`: draw the agent's plan into `root`, replacing what was there. Each step is
/// `{ label, detail, state }` with `state` one of pending, running, done, failed, skipped. The
/// header folds it to the step in progress and fires `atelier:toggle` with `{ open }`.
export function planView(root, { title = "Plan", steps = [], open } = {}) {
  const closed = open === undefined ? root.classList.contains("at-plan--closed") : !open;
  root.className = `at-plan${closed ? " at-plan--closed" : ""}`;
  root.replaceChildren();
  const settled = steps.filter((step) => step.state === "done" || step.state === "skipped").length;
  const header = element("button", "at-plan__header");
  header.type = "button";
  const bar = element("span", `at-progress${settled === steps.length && steps.length ? " at-progress--done" : ""}`);
  const fill = element("span");
  fill.style.width = `${steps.length ? (settled / steps.length) * 100 : 0}%`;
  bar.append(fill);
  header.append(element("span", "", title), element("span", "at-plan__count", `${settled}/${steps.length}`), bar);
  const list = element("ol", "at-steps");
  for (const step of steps) {
    const item = element("li", `at-step at-step--${step.state || "pending"}`);
    item.append(element("span", "", step.label));
    if (step.detail) item.append(element("span", "at-step__detail", step.detail));
    list.append(item);
  }
  root.append(header, list);
  foldablePlan(root);
  return root;
}

/// `agent::ChangedFiles`: draw the files a turn changed into `root`. Each file is
/// `{ path, kind, added, removed }` with `kind` one of A, M (the default), D, R. Pressing a row
/// fires `atelier:open-file` with `{ index, path }`. `actions` go at the header's end.
export function changedFiles(root, { title = "Changed files", files = [], actions = [] } = {}) {
  root.className = "at-changes";
  root.replaceChildren();
  const lines = (added, removed) => {
    const counts = element("span", "at-changes__lines");
    counts.append(element("span", "", `+${added}`), element("span", "", `−${removed}`));
    return counts;
  };
  const total = files.reduce((sum, file) => [sum[0] + (file.added || 0), sum[1] + (file.removed || 0)], [0, 0]);
  const header = element("div", "at-changes__header");
  header.append(
    element("span", "at-changes__title", title),
    element("span", "at-changes__count", String(files.length)),
    lines(...total),
    ...actions,
  );
  root.append(header);
  files.forEach((file, index) => {
    const row = element("button", "at-change");
    row.type = "button";
    row.dataset.kind = file.kind || "M";
    const path = file.path.replace(/\/+$/, "");
    const at = path.lastIndexOf("/");
    const name = element("span", "at-change__path");
    name.append(element("span", "at-change__name", path.slice(at + 1)), element("span", "at-change__folder", at < 0 ? "" : path.slice(0, at)));
    row.append(name, lines(file.added || 0, file.removed || 0));
    row.title = path;
    row.addEventListener("click", () =>
      root.dispatchEvent(new CustomEvent("atelier:open-file", { bubbles: true, detail: { index, path } })),
    );
    root.append(row);
  });
  return root;
}

/// `graph::NodeCanvas`: a node graph on a pannable canvas in `root` (give it a height).
///
/// Each node is `{ title, icon, x, y, width, inputs, outputs, fields, comments, state, progress,
/// seconds, byAgent }`: ports are `{ name, kind, many }` with `kind` an index into `portTypes` (it
/// picks the port colour) and `many` marking an input that takes any number of wires, as
/// `graph::Port::many`; fields are `{ type: "number" | "choice" | "text", name, value, fraction }`,
/// and `state` is idle, queued, running (with `progress` 0–1), working (running with no measure,
/// as `NodeState::Working`), done (with `seconds`), cached, failed, needs-answer or needs-choice (the last two wait on the person). `comments` are notes left on the node, each showing its first four lines with the
/// whole text in its title; pressing one fires `atelier:node-comment` with `{ id, index, target }`
/// for the application to edit over `target` (with `inlineEdit`, multiline) and `update` the node.
/// Wires are `{ from, output, to, input }` by node id, and only join ports of one kind.
///
/// The person drags nodes, draws wires from an output to an input, picks a wire up by its
/// input, pans with the background or the wheel, and deletes the selected node with Delete.
/// What they do fires `atelier:node-select`, `node-move`, `node-connect`, `node-disconnect`,
/// `node-remove`, `node-keep` and `node-undo` on `root`, after the canvas has applied it.
/// How many lines of a node's comment show on the canvas, as `graph::COMMENT_LINES`.
const COMMENT_LINES = 4;

export function nodeCanvas(root, { portTypes = [], nodes = [], wires = [], legend = true, labels = {} } = {}) {
  const words = { addedByAgent: "Added by the assistant", keep: "Keep", undo: "Undo", resetView: "Reset view", queued: "Queued", cached: "Cached", working: "Working", needsAnswer: "Needs you", needsChoice: "Pick one", ...labels };
  const graph = new Map();
  let links = [];
  let next = 0;
  let pan = { x: 16, y: 24 };
  let selected = null;
  let drag = null;
  root.classList.add("at-node-canvas");
  root.tabIndex = 0;
  root.replaceChildren();
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.classList.add("at-node-canvas__wires");
  const layer = element("div", "at-node-canvas__layer");
  root.append(svg, layer);
  const emit = (name, detail) => root.dispatchEvent(new CustomEvent(`atelier:${name}`, { bubbles: true, detail }));
  const color = (kind) => `var(--at-port-${(kind || 0) % 5})`;

  if (legend) {
    const box = element("div", "at-node-canvas__legend");
    const reset = element("button", "at-button at-button--ghost at-button--sm", words.resetView);
    reset.type = "button";
    reset.addEventListener("click", () => api.resetView());
    box.append(reset);
    portTypes.forEach((name, kind) => {
      const item = element("span");
      const dot = element("span", "at-status-dot");
      dot.style.background = color(kind);
      item.append(dot, name);
      box.append(item);
    });
    root.append(box);
  }

  const portKind = (id, index, output) => graph.get(id)?.[output ? "outputs" : "inputs"]?.[index]?.kind;
  const same = (a, b) => a.from === b.from && a.output === b.output && a.to === b.to && a.input === b.input;
  const takesMany = (id, input) => !!graph.get(id)?.inputs?.[input]?.many;
  const canConnect = (wire) =>
    wire.from !== wire.to && !links.some((old) => same(old, wire)) && portKind(wire.from, wire.output, true) !== undefined && portKind(wire.from, wire.output, true) === portKind(wire.to, wire.input, false);

  function stateMark(node) {
    const mark = element("span", "at-node__state");
    switch (node.state) {
      case "queued":
        mark.textContent = words.queued;
        break;
      case "running":
        mark.append(`${Math.round((node.progress || 0) * 100)} %`, element("span", "at-spinner"));
        break;
      case "working":
        mark.append(words.working, element("span", "at-spinner"));
        break;
      case "done":
        mark.classList.add("at-node__state--done");
        if (node.seconds != null) mark.textContent = `${node.seconds.toFixed(1)} s`;
        break;
      case "cached":
        mark.textContent = words.cached;
        break;
      case "failed":
        mark.classList.add("at-node__state--failed");
        mark.textContent = "!";
        break;
      case "needs-answer":
      case "needs-choice":
        mark.classList.add("at-node__state--needs-person");
        mark.textContent = node.state === "needs-answer" ? words.needsAnswer : words.needsChoice;
        break;
      default:
        if (node.byAgent) {
          mark.classList.add("at-node__state--agent");
          mark.append(icon("sparkles", { size: 12 }));
        }
    }
    return mark;
  }

  function drawNode(id, node) {
    const card = element("div", "at-node");
    card.dataset.node = id;
    card.style.left = `${node.x || 0}px`;
    card.style.top = `${node.y || 0}px`;
    card.style.width = `${node.width || 200}px`;
    card.classList.toggle("at-node--agent", !!node.byAgent);
    card.classList.toggle("is-selected", selected === id);
    card.classList.toggle("is-running", node.state === "running" || node.state === "working");
    card.classList.toggle("is-failed", node.state === "failed");
    card.classList.toggle("is-waiting", node.state === "needs-answer" || node.state === "needs-choice");
    const header = element("div", "at-node__header");
    if (node.icon) header.append(icon(node.icon));
    header.append(element("span", "at-node__title", node.title), stateMark(node));
    card.append(header);
    if (node.state === "running" || node.state === "working") {
      const bar = element("div", `at-node__progress${node.state === "working" ? " at-node__progress--sweep" : ""}`);
      const fill = element("span");
      if (node.state === "running") fill.style.width = `${(node.progress || 0) * 100}%`;
      bar.append(fill);
      card.append(bar);
    }
    const inputs = node.inputs || [];
    const outputs = node.outputs || [];
    const rows = Math.max(inputs.length, outputs.length);
    if (rows) {
      const ports = element("div", "at-node__ports");
      for (let row = 0; row < rows; row++) {
        const line = element("div", "at-node__row");
        line.append(element("span", "", inputs[row]?.name || ""), element("span", "", outputs[row]?.name || ""));
        for (const [list, output] of [[inputs, false], [outputs, true]]) {
          const port = list[row];
          if (!port) continue;
          const socket = element("span", `at-node__socket at-node__socket--${output ? "out" : "in"}`);
          socket.dataset.kind = port.kind || 0;
          if (!output && port.many) socket.classList.add("at-node__socket--many");
          socket.dataset.index = row;
          socket.title = portTypes[port.kind] ? `${port.name} · ${portTypes[port.kind]}` : port.name;
          const wired = links.some((wire) => (output ? wire.from === id && wire.output === row : wire.to === id && wire.input === row));
          socket.classList.toggle("is-wired", wired);
          line.append(socket);
        }
        ports.append(line);
      }
      card.append(ports);
    }
    if (node.fields?.length) {
      const fields = element("div", "at-node__fields");
      for (const field of node.fields) {
        const row = element("div", `at-node__field at-node__field--${field.type || "number"}`);
        if (field.fraction != null) row.style.setProperty("--fraction", String(field.fraction));
        row.append(element("span", "", field.name), element("span", "", field.value ?? ""));
        fields.append(row);
      }
      card.append(fields);
    }
    if (node.comments?.length) {
      const notes = element("div", "at-node__comments");
      node.comments.forEach((text, index) => {
        const lines = String(text).split("\n");
        const preview = lines.length > COMMENT_LINES ? `${lines.slice(0, COMMENT_LINES).join("\n")}…` : String(text);
        const note = element("div", "at-node__comment", preview);
        note.dataset.index = String(index);
        note.title = String(text);
        notes.append(note);
      });
      card.append(notes);
    }
    if (node.byAgent) {
      const footer = element("div", "at-node__agent", words.addedByAgent);
      const buttons = element("div");
      const undo = element("button", "at-button at-button--ghost at-button--sm", words.undo);
      const keep = element("button", "at-button at-button--sm", words.keep);
      undo.type = keep.type = "button";
      undo.addEventListener("click", () => {
        api.undoAgentNode(id);
        emit("node-undo", { id });
      });
      keep.addEventListener("click", () => {
        api.update(id, { byAgent: false });
        emit("node-keep", { id });
      });
      buttons.append(undo, keep);
      footer.append(buttons);
      card.append(footer);
    }
    return card;
  }

  function socketCentre(id, index, output) {
    const socket = layer.querySelector(`.at-node[data-node="${id}"] .at-node__socket--${output ? "out" : "in"}[data-index="${index}"]`);
    if (!socket) return null;
    const box = socket.getBoundingClientRect();
    const frame = root.getBoundingClientRect();
    return { x: box.left + box.width / 2 - frame.left, y: box.top + box.height / 2 - frame.top };
  }

  function curve(from, to) {
    const reach = Math.max(Math.abs(to.x - from.x) * 0.5, 48);
    return `M ${from.x} ${from.y} C ${from.x + reach} ${from.y}, ${to.x - reach} ${to.y}, ${to.x} ${to.y}`;
  }

  function drawWires() {
    svg.replaceChildren();
    const add = (from, to, kind, strong) => {
      if (!from || !to) return;
      const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
      path.setAttribute("d", curve(from, to));
      path.style.stroke = color(kind);
      if (strong) path.classList.add("is-strong");
      svg.append(path);
    };
    for (const wire of links) {
      add(socketCentre(wire.from, wire.output, true), socketCentre(wire.to, wire.input, false), portKind(wire.from, wire.output, true), selected === wire.from || selected === wire.to);
    }
    if (drag?.type === "wire") add(socketCentre(drag.from, drag.output, true), drag.cursor, portKind(drag.from, drag.output, true), true);
  }

  function draw() {
    root.style.setProperty("--_pan-x", `${pan.x}px`);
    root.style.setProperty("--_pan-y", `${pan.y}px`);
    layer.replaceChildren(...[...graph].map(([id, node]) => drawNode(id, node)));
    // While a wire is dragged, inputs it cannot join step back.
    if (drag?.type === "wire") {
      for (const socket of layer.querySelectorAll(".at-node__socket--in")) {
        const to = Number(socket.closest(".at-node").dataset.node);
        socket.classList.toggle("is-muted", !canConnect({ from: drag.from, output: drag.output, to, input: Number(socket.dataset.index) }));
      }
    }
    drawWires();
  }

  const point = (event) => {
    const frame = root.getBoundingClientRect();
    return { x: event.clientX - frame.left, y: event.clientY - frame.top };
  };

  root.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 && event.button !== 1) return;
    if (event.target.closest("button, .at-node-canvas__legend")) return;
    root.focus({ preventScroll: true });
    const socket = event.target.closest(".at-node__socket");
    const card = event.target.closest(".at-node");
    const note = event.target.closest(".at-node__comment");
    if (note && card && event.button === 0) {
      // A note asks to be edited; the node is selected but stays where it is.
      const id = Number(card.dataset.node);
      if (selected !== id) {
        api.select(id);
        emit("node-select", { id });
      }
      // Selecting redraws the cards, so the note is found again in the new one.
      const index = Number(note.dataset.index);
      const target = layer.querySelector(`.at-node[data-node="${id}"] .at-node__comment[data-index="${index}"]`) || note;
      emit("node-comment", { id, index, target });
      event.preventDefault();
      return;
    }
    if (socket && card) {
      const id = Number(card.dataset.node);
      const index = Number(socket.dataset.index);
      if (socket.classList.contains("at-node__socket--out")) {
        drag = { type: "wire", from: id, output: index, cursor: point(event) };
      } else {
        // Pulling a wired input picks its wire up again; on one that takes many, the last drawn.
        const wire = links.findLast((wire) => wire.to === id && wire.input === index);
        if (!wire) return;
        links = links.filter((other) => other !== wire);
        emit("node-disconnect", { wire });
        drag = { type: "wire", from: wire.from, output: wire.output, cursor: point(event) };
      }
    } else if (card && event.button === 0) {
      const id = Number(card.dataset.node);
      if (selected !== id) {
        api.select(id);
        emit("node-select", { id });
      }
      drag = { type: "node", id, last: point(event), moved: false };
    } else {
      if (event.button === 0 && selected !== null) {
        api.select(null);
        emit("node-select", { id: null });
      }
      drag = { type: "pan", last: point(event) };
    }
    root.setPointerCapture(event.pointerId);
    draw();
    event.preventDefault();
  });

  root.addEventListener("pointermove", (event) => {
    if (!drag) return;
    const at = point(event);
    if (drag.type === "pan") {
      pan = { x: pan.x + at.x - drag.last.x, y: pan.y + at.y - drag.last.y };
      drag.last = at;
      draw();
    } else if (drag.type === "node") {
      const node = graph.get(drag.id);
      node.x = (node.x || 0) + at.x - drag.last.x;
      node.y = (node.y || 0) + at.y - drag.last.y;
      drag.last = at;
      drag.moved = true;
      const card = layer.querySelector(`.at-node[data-node="${drag.id}"]`);
      card.style.left = `${node.x}px`;
      card.style.top = `${node.y}px`;
      card.classList.add("is-dragging");
      drawWires();
    } else {
      drag.cursor = at;
      drawWires();
    }
  });

  const finish = (event) => {
    if (!drag) return;
    const ended = drag;
    drag = null;
    if (ended.type === "node" && ended.moved) emit("node-move", { id: ended.id });
    if (ended.type === "wire") {
      const target = document.elementFromPoint(event.clientX, event.clientY)?.closest(".at-node__socket--in");
      const card = target?.closest(".at-node");
      if (target && card) {
        const wire = { from: ended.from, output: ended.output, to: Number(card.dataset.node), input: Number(target.dataset.index) };
        if (canConnect(wire)) {
          const replaced = takesMany(wire.to, wire.input) ? undefined : links.find((old) => old.to === wire.to && old.input === wire.input);
          links = links.filter((old) => old !== replaced);
          links.push(wire);
          if (replaced) emit("node-disconnect", { wire: replaced });
          emit("node-connect", { wire });
        }
      }
    }
    draw();
  };
  root.addEventListener("pointerup", finish);
  root.addEventListener("pointercancel", finish);

  root.addEventListener(
    "wheel",
    (event) => {
      pan = { x: pan.x - event.deltaX, y: pan.y - event.deltaY };
      draw();
      event.preventDefault();
    },
    { passive: false },
  );

  root.addEventListener("keydown", (event) => {
    if ((event.key === "Delete" || event.key === "Backspace") && selected !== null) {
      const id = selected;
      api.remove(id);
      emit("node-remove", { id });
      event.preventDefault();
    } else if (event.key === "Escape" && selected !== null) {
      api.select(null);
      emit("node-select", { id: null });
    }
  });

  const api = {
    add(node) {
      const id = next++;
      graph.set(id, { ...node });
      draw();
      return id;
    },
    remove(id) {
      graph.delete(id);
      links = links.filter((wire) => wire.from !== id && wire.to !== id);
      if (selected === id) selected = null;
      draw();
    },
    update(id, patch) {
      const node = graph.get(id);
      if (!node) return;
      Object.assign(node, patch);
      draw();
    },
    setState(id, state, { progress, seconds } = {}) {
      api.update(id, { state, progress, seconds });
    },
    connect(wire) {
      if (!canConnect(wire)) return false;
      if (!takesMany(wire.to, wire.input)) links = links.filter((old) => !(old.to === wire.to && old.input === wire.input));
      links.push({ ...wire });
      draw();
      return true;
    },
    disconnect(wire) {
      links = links.filter((old) => !same(old, wire));
      draw();
    },
    select(id) {
      selected = id;
      // The touched node comes to the front.
      if (id !== null && graph.has(id)) {
        const node = graph.get(id);
        graph.delete(id);
        graph.set(id, node);
      }
      draw();
    },
    // Wires what fed its first input to every input it fed: all of them into an input that takes
    // many, the first into an ordinary one.
    undoAgentNode(id) {
      const first = links.find((wire) => wire.to === id);
      const sources = first ? links.filter((wire) => wire.to === id && wire.input === first.input) : [];
      const targets = links.filter((wire) => wire.from === id);
      api.remove(id);
      for (const target of targets) {
        for (const source of takesMany(target.to, target.input) ? sources : sources.slice(0, 1)) {
          api.connect({ from: source.from, output: source.output, to: target.to, input: target.input });
        }
      }
    },
    resetView() {
      pan = { x: 16, y: 24 };
      draw();
    },
    get selected() {
      return selected;
    },
    nodes: () => [...graph].map(([id, node]) => ({ id, ...node })),
    wires: () => links.map((wire) => ({ ...wire })),
    canConnect,
    downstream(id) {
      const found = [id];
      for (let index = 0; index < found.length; index++) {
        for (const wire of links) if (wire.from === found[index] && !found.includes(wire.to)) found.push(wire.to);
      }
      return found;
    },
    executionOrder() {
      const remaining = [...graph.keys()].sort((a, b) => a - b);
      const order = [];
      while (remaining.length) {
        const ready = remaining.findIndex((id) => links.filter((wire) => wire.to === id).every((wire) => !remaining.includes(wire.from)));
        order.push(remaining.splice(Math.max(ready, 0), 1)[0]);
      }
      return order;
    },
  };

  for (const node of nodes) api.add(node);
  for (const wire of wires) api.connect(wire);
  // Wires follow the cards' measured sockets, so draw again once fonts and layout settle.
  requestAnimationFrame(draw);
  if (typeof ResizeObserver !== "undefined") new ResizeObserver(() => drawWires()).observe(root);
  return api;
}

/// Whether every word of `query` is in one of `texts`, ignoring case.
function matchesAll(query, texts) {
  const haystack = texts.filter(Boolean).map((text) => String(text).toLowerCase());
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => haystack.some((text) => text.includes(word)));
}

/// `FormField` and `FormGroup`, built from a setting `{ label, description, error, beside,
/// control }` and a group `{ title, description, settings }`.
function formGroup(group, settings) {
  const box = element("section", "at-form-group");
  if (group.title) {
    const heading = element("div");
    heading.append(element("h3", "at-form-group__title", group.title));
    if (group.description) heading.append(element("p", "at-form-group__description", group.description));
    box.append(heading);
  }
  const card = element("div", "at-form-group__card");
  for (const setting of settings) {
    const field = element("div", `at-form-field${setting.beside ? " at-form-field--beside" : ""}`);
    field.append(element("label", "", setting.label));
    const control = typeof setting.control === "function" ? setting.control() : setting.control;
    if (control) field.append(control);
    if (setting.description) field.append(element("span", "at-form-field__help", setting.description));
    if (setting.error) field.append(element("span", "at-form-field__error", setting.error));
    card.append(field);
  }
  box.append(card);
  return box;
}

/// `PreferencesWindow`: pages in a sidebar with a search over every setting, the open page in a
/// readable column. Each page is `{ title, icon, description, keywords, groups, content }`, each
/// group `{ title, description, settings }`, and each setting `{ label, description, keywords,
/// error, beside, control }` where `control` is an element, or a function that makes one (a
/// search draws a page's matching settings again, so pass a function when a control is shared).
/// `content` is anything else on the page, an element or a function. `actions` sit at the end
/// of every page, the last at the trailing edge. Opening a page fires `atelier:page` with
/// `{ index }`. Returns `{ select(index), search(text), get page() }`.
export function preferences(root, { pages = [], selected = 0, actions = [], labels = {} } = {}) {
  const words = { search: "Search settings", nothing: "Nothing matches “{}”", found: "{} found", ...labels };
  root.classList.add("at-preferences");
  root.replaceChildren();
  const nav = element("nav", "at-sidebar at-chrome at-preferences__nav");
  const field = element("label", "at-field");
  field.append(icon("search"));
  const input = element("input");
  input.type = "search";
  input.placeholder = words.search;
  field.append(input);
  nav.append(field);
  const items = pages.map((page, index) => {
    const item = element("button", "at-list-item");
    item.type = "button";
    if (page.icon) item.append(icon(page.icon));
    item.append(element("span", "at-list-item__label", page.title));
    item.addEventListener("click", () => api.select(index, true));
    nav.append(item);
    return item;
  });
  const main = element("main", "at-preferences__page");
  const column = element("div", "at-preferences__column");
  main.append(column);
  root.append(nav, main);
  const make = (thing) => (typeof thing === "function" ? thing() : thing);

  function draw() {
    const query = input.value.trim();
    column.replaceChildren();
    items.forEach((item, index) => item.setAttribute("aria-selected", String(!query && index === selected)));
    if (!query) {
      const page = pages[selected];
      if (!page) return;
      const header = element("header");
      header.append(element("h2", "", page.title));
      if (page.description) header.append(element("p", "", page.description));
      column.append(header);
      for (const group of page.groups || []) column.append(formGroup(group, group.settings || []));
      if (page.content) column.append(make(page.content));
      if (actions.length) {
        const row = element("div", "at-preferences__actions");
        row.append(...actions.map(make));
        column.append(row);
      }
      return;
    }
    let found = 0;
    const results = [];
    pages.forEach((page, index) => {
      // A page's name and keywords bring in all of it; its description is too broad to.
      const pageMatches = matchesAll(query, [page.title, ...(page.keywords || [])]);
      const groups = [];
      for (const group of page.groups || []) {
        const all = pageMatches || matchesAll(query, [group.title]);
        const settings = (group.settings || []).filter((setting) => all || matchesAll(query, [setting.label, setting.description, ...(setting.keywords || [])]));
        if (!settings.length) continue;
        found += settings.length;
        groups.push(formGroup(group, settings));
      }
      if (!groups.length && !(pageMatches && page.content)) return;
      if (!groups.length) found += 1;
      const result = element("section", "at-preferences__result");
      const link = element("button", "at-preferences__link");
      link.type = "button";
      if (page.icon) link.append(icon(page.icon, { size: 13 }));
      link.append(page.title);
      link.addEventListener("click", () => api.select(index, true));
      result.append(link, ...groups);
      results.push(result);
    });
    if (!found) column.append(element("p", "at-preferences__empty", words.nothing.replace("{}", query)));
    else column.append(element("span", "at-preferences__found", words.found.replace("{}", found)), ...results);
  }

  input.addEventListener("input", draw);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && input.value) {
      input.value = "";
      draw();
      event.stopPropagation();
    }
  });

  const api = {
    select(index, fromPerson = false) {
      selected = index;
      input.value = "";
      draw();
      main.scrollTop = 0;
      if (fromPerson) root.dispatchEvent(new CustomEvent("atelier:page", { bubbles: true, detail: { index } }));
    },
    search(text) {
      input.value = text;
      draw();
    },
    get page() {
      return selected;
    },
  };
  draw();
  hydrate(root);
  return api;
}

/// "⌘⇧S" on macOS, "Ctrl+Shift+S" elsewhere, from a `keydown` event, as `keystroke_label`
/// prints a gpui keystroke. Returns null for a modifier pressed alone.
export function keystrokeLabel(event) {
  if (["Shift", "Control", "Alt", "Meta", "CapsLock", "Fn"].includes(event.key)) return null;
  const names = { " ": "Space", Escape: "Esc", ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓", PageUp: "Page Up", PageDown: "Page Down" };
  let key = names[event.key] || (event.key.length === 1 ? event.key.toUpperCase() : event.key);
  if (event.code?.startsWith("Key")) key = event.code.slice(3);
  if (event.code?.startsWith("Digit")) key = event.code.slice(5);
  const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
  if (mac) return `${event.ctrlKey ? "⌃" : ""}${event.altKey ? "⌥" : ""}${event.shiftKey ? "⇧" : ""}${event.metaKey ? "⌘" : ""}${key}`;
  return [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Super", key].filter(Boolean).join("+");
}

/// `KeybindingList`: key bindings, grouped, that record new keys. `groups` is `[{ title,
/// bindings: [{ label, scope, keys, changed, conflict }] }]`; rows count from 0 across groups.
/// Pressing a key chip, "None" or + records: the next key press fires `atelier:keybinding` with
/// `{ row, slot, key }` (`key` null for Escape). × fires `atelier:keybinding-remove` with
/// `{ row, slot }` and the reset button `atelier:keybinding-reset` with `{ row }`. Call
/// `update(groups)` with the new keys. Returns `{ update(groups), get recording() }`.
export function keybindings(root, { groups = [], labels = {} } = {}) {
  const words = { pressAKey: "Press a key…", none: "None", add: "Add a shortcut", reset: "Reset to default", alsoRuns: "Also runs {}", ...labels };
  let recording = null;
  root.classList.add("at-keybindings");
  root.tabIndex = -1;
  const emit = (name, detail) => root.dispatchEvent(new CustomEvent(`atelier:${name}`, { bubbles: true, detail }));
  const small = (text, extra = "") => {
    const button = element("button", `at-button at-button--sm ${extra}`.trim(), text);
    button.type = "button";
    return button;
  };
  const record = (row, slot) => {
    recording = { row, slot };
    draw();
    root.focus();
  };

  function draw() {
    root.replaceChildren();
    let row = 0;
    for (const group of groups) {
      if (group.title) root.append(element("span", "at-caption", group.title));
      for (const binding of group.bindings || []) {
        const index = row++;
        const keys = binding.keys || [];
        const line = element("div", "at-keybinding");
        line.append(element("span", "at-keybinding__label", binding.label));
        if (binding.scope) line.append(element("span", "at-keybinding__scope", binding.scope));
        if (binding.conflict) line.append(element("span", "at-keybinding__conflict", words.alsoRuns.replace("{}", binding.conflict)));
        const armed = (slot) => recording && recording.row === index && recording.slot === slot;
        keys.forEach((key, slot) => {
          const holder = element("span", "at-keybinding__key");
          const chip = small(armed(slot) ? words.pressAKey : key);
          chip.setAttribute("aria-pressed", String(!!armed(slot)));
          chip.addEventListener("click", () => record(index, slot));
          holder.append(chip);
          if (keys.length > 1) {
            const remove = small("", "at-button--ghost at-button--icon");
            remove.append(icon("close", { size: 12 }));
            remove.title = `Remove ${key}`;
            remove.addEventListener("click", () => emit("keybinding-remove", { row: index, slot }));
            holder.append(remove);
          }
          line.append(holder);
        });
        if (armed(keys.length)) {
          const waiting = small(words.pressAKey);
          waiting.setAttribute("aria-pressed", "true");
          line.append(waiting);
        }
        else if (!keys.length) {
          const none = small(words.none);
          none.addEventListener("click", () => record(index, 0));
          line.append(none);
        }
        const add = small("", "at-button--ghost at-button--icon");
        add.append(icon("plus", { size: 12 }));
        add.title = words.add;
        add.addEventListener("click", () => record(index, keys.length));
        line.append(add);
        const slot = element("span", "at-keybinding__slot");
        if (binding.changed) {
          const reset = small("", "at-button--ghost at-button--icon");
          reset.append(icon("undo", { size: 12 }));
          reset.title = words.reset;
          reset.addEventListener("click", () => emit("keybinding-reset", { row: index }));
          slot.append(reset);
        }
        line.append(slot);
        root.append(line);
      }
    }
  }

  root.addEventListener("keydown", (event) => {
    if (!recording) return;
    const key = event.key === "Escape" ? null : keystrokeLabel(event);
    if (key === null && event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    const { row, slot } = recording;
    recording = null;
    draw();
    emit("keybinding", { row, slot, key });
  });

  draw();
  return {
    update(next) {
      groups = next;
      draw();
    },
    get recording() {
      return recording;
    },
  };
}

// ---------------------------------------------------------------- choices, the queue, conversations

/// `ChoiceCard`: a question the agent asked with fixed answers. `options` are
/// `[{ label, detail }]` (or strings). With one answer to give, each option answers on a press;
/// `multiple` gives each a checkbox and a Send button. Picking fires `atelier:choose` with
/// `{ picked }` (indices) and the card then shows the pick and takes no more. Returns
/// `{ answer(picked), get picked() }`.
export function choiceCard(root, { question, options = [], multiple = false, picked = [], answered = false, labels = {} } = {}) {
  const words = { send: "Send", pickAny: "Choose any that apply", ...labels };
  const choices = options.map((option) => (typeof option === "string" ? { label: option } : option));
  let ticked = [...picked];
  let done = answered;
  root.classList.add("at-card", "at-choice-card");

  const choose = (indices) => {
    done = true;
    ticked = [...indices].sort((a, b) => a - b);
    draw();
    root.dispatchEvent(new CustomEvent("atelier:choose", { bubbles: true, detail: { picked: ticked } }));
  };

  function draw() {
    root.replaceChildren();
    const header = element("div", "at-choice-card__header");
    header.append(element("strong", null, question));
    if (multiple) header.append(element("span", "at-choice-card__hint", words.pickAny));
    root.append(header);
    choices.forEach((choice, index) => {
      const chosen = ticked.includes(index);
      if (multiple) {
        const row = element("label", "at-checkbox at-choice-card__check");
        const input = element("input");
        input.type = "checkbox";
        input.checked = chosen;
        input.disabled = done;
        input.addEventListener("change", () => {
          ticked = input.checked ? [...ticked, index] : ticked.filter((at) => at !== index);
          send.disabled = !ticked.length;
        });
        const text = element("span", "at-choice-card__text");
        text.append(element("span", null, choice.label));
        if (choice.detail) text.append(element("span", "at-list-item__description", choice.detail));
        row.append(input, text);
        root.append(row);
      } else {
        const row = element("button", "at-list-item at-choice-card__option");
        row.type = "button";
        row.disabled = done && !chosen;
        row.setAttribute("aria-selected", String(chosen));
        row.append(icon(chosen ? "check" : "chevron-right"));
        const text = element("span", "at-list-item__label");
        text.append(element("span", null, choice.label));
        if (choice.detail) text.append(element("span", "at-list-item__description", choice.detail));
        row.append(text);
        if (!done) row.addEventListener("click", () => choose([index]));
        root.append(row);
      }
    });
    const send = element("button", "at-button at-button--primary at-button--sm");
    send.type = "button";
    send.append(icon("arrow-up"), words.send);
    send.disabled = !ticked.length;
    send.addEventListener("click", () => choose(ticked));
    if (multiple && !done) {
      const row = element("div", "at-choice-card__send");
      row.append(send);
      root.append(row);
    }
  }

  draw();
  return {
    answer(indices) {
      done = true;
      ticked = [...indices];
      draw();
    },
    get picked() {
      return ticked;
    },
  };
}

/// `MessageQueue`: the messages sent while the agent was still answering, between the
/// transcript and the composer. `messages` are `[{ text, attachments }]` (or strings). Fires
/// `atelier:queue-send-now`, `queue-edit` and `queue-remove` with `{ index }`, and
/// `atelier:queue-pause` with `{ paused }`. Hidden while empty. Returns `{ update({ messages,
/// paused, editable }) }`.
export function messageQueue(root, { messages = [], paused = false, editable = true, labels = {} } = {}) {
  const words = {
    queued: (count) => `${count} queued`,
    queuePaused: (count) => `${count} queued, paused`,
    pause: "Pause",
    resume: "Resume",
    sendNow: "Send now",
    sendNowHint: "Stop the current reply and send this next",
    edit: "Edit",
    remove: "Remove",
    ...labels,
  };
  let state = { messages, paused, editable };
  root.classList.add("at-queue");
  const emit = (name, detail) => root.dispatchEvent(new CustomEvent(`atelier:${name}`, { bubbles: true, detail }));
  const button = (label, className = "") => {
    const node = element("button", `at-button at-button--ghost at-button--sm ${className}`.trim(), label);
    node.type = "button";
    return node;
  };

  function draw() {
    const list = state.messages.map((message) => (typeof message === "string" ? { text: message } : message));
    root.hidden = !list.length;
    root.replaceChildren();
    const header = element("div", "at-queue__header");
    header.append(element("span", `at-queue__count${state.paused ? " is-paused" : ""}`, (state.paused ? words.queuePaused : words.queued)(list.length)));
    const pause = button("");
    pause.append(icon(state.paused ? "play" : "pause"), state.paused ? words.resume : words.pause);
    pause.addEventListener("click", () => emit("queue-pause", { paused: !state.paused }));
    header.append(pause);
    root.append(header);
    const rows = element("div", "at-queue__list");
    list.forEach((message, index) => {
      const row = element("div", "at-queue__message");
      row.title = message.text;
      const preview = message.text.split(/\s+/).filter(Boolean).join(" ");
      const extra = (message.attachments || []).length ? ` · ${message.attachments.join(", ")}` : "";
      row.append(element("span", "at-queue__text", preview + extra));
      const now = button(words.sendNow);
      now.dataset.tooltip = words.sendNowHint;
      now.addEventListener("click", () => emit("queue-send-now", { index }));
      const edit = button(words.edit);
      edit.disabled = !state.editable;
      edit.addEventListener("click", () => emit("queue-edit", { index }));
      const remove = button("", "at-button--icon");
      remove.append(icon("close", { size: 12 }));
      remove.dataset.tooltip = words.remove;
      remove.addEventListener("click", () => emit("queue-remove", { index }));
      row.append(now, edit, remove);
      rows.append(row);
    });
    root.append(rows);
  }

  draw();
  return {
    update(next) {
      state = { ...state, ...next };
      draw();
    },
  };
}

const STATUS_WORDS = { running: "Working", awaitingApproval: "Needs approval" };

/// `ConversationList`: past conversations with a search, Recent and Archived, and "New
/// conversation". `conversations` are `[{ title, preview, when, status }]` with `status`
/// `"running"` or `"awaitingApproval"` while a turn is live. The search keeps the ones whose
/// title or preview has every word. Fires `atelier:conversation-open` and `conversation-more`
/// (with the button's rectangle, for a menu) with `{ index }`, `atelier:conversation-new`, and
/// `atelier:conversation-archived` with `{ archived }`. Returns `{ update({ conversations,
/// selected, archived }), search(text) }`.
export function conversationList(root, { conversations = [], selected = null, archived = null, labels = {} } = {}) {
  const words = {
    newConversation: "New conversation",
    search: "Search conversations",
    recent: "Recent",
    archived: "Archived",
    untitled: "Untitled conversation",
    none: "No conversations yet",
    nothing: "Nothing matches “{}”",
    more: "More actions",
    status: STATUS_WORDS,
    ...labels,
  };
  let state = { conversations, selected, archived };
  root.classList.add("at-conversations");
  const emit = (name, detail) => root.dispatchEvent(new CustomEvent(`atelier:${name}`, { bubbles: true, detail }));
  root.replaceChildren();
  const top = element("div", "at-conversations__top");
  const create = element("button", "at-button at-button--sm");
  create.type = "button";
  create.append(icon("plus"), words.newConversation);
  create.addEventListener("click", () => emit("conversation-new", {}));
  const field = element("label", "at-field at-field--sm");
  field.append(icon("search"));
  const input = element("input");
  input.type = "search";
  input.placeholder = words.search;
  field.append(input);
  const tabs = element("div", "at-segmented at-segmented--sm");
  for (const [index, label] of [words.recent, words.archived].entries()) {
    const tab = element("button", null, label);
    tab.type = "button";
    tab.addEventListener("click", () => emit("conversation-archived", { archived: index === 1 }));
    tabs.append(tab);
  }
  top.append(create, field, tabs);
  const list = element("div", "at-conversations__list");
  root.append(top, list);

  function draw() {
    tabs.hidden = state.archived == null;
    [...tabs.children].forEach((tab, index) => tab.setAttribute("aria-pressed", String(index === Number(Boolean(state.archived)))));
    const query = input.value.trim();
    list.replaceChildren();
    state.conversations.forEach((conversation, index) => {
      if (!matchesAll(query, [conversation.title, conversation.preview])) return;
      const row = element("div", "at-conversation");
      row.tabIndex = 0;
      row.setAttribute("role", "button");
      if (index === state.selected) row.setAttribute("aria-current", "true");
      const first = element("div", "at-conversation__line");
      first.append(element("span", "at-conversation__title", conversation.title || words.untitled));
      const live = words.status[conversation.status];
      if (live) {
        const badge = element("span", `at-conversation__status at-conversation__status--${conversation.status}`);
        badge.append(conversation.status === "running" ? element("span", "at-spinner at-spinner--agent") : element("span", "at-status-dot at-status-dot--warning"), live);
        first.append(badge);
      } else if (conversation.when) {
        first.append(element("span", "at-conversation__when", conversation.when));
      }
      const more = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      more.type = "button";
      more.dataset.tooltip = words.more;
      more.append(icon("more"));
      more.addEventListener("click", (event) => {
        event.stopPropagation();
        emit("conversation-more", { index, rect: more.getBoundingClientRect() });
      });
      first.append(more);
      row.append(first);
      if (conversation.preview) row.append(element("div", "at-conversation__preview", conversation.preview.split(/\s+/).filter(Boolean).join(" ")));
      const open = () => emit("conversation-open", { index });
      row.addEventListener("click", open);
      row.addEventListener("keydown", (event) => {
        if (event.target === row && (event.key === "Enter" || event.key === " ")) open(), event.preventDefault();
      });
      list.append(row);
    });
    if (!list.children.length) {
      list.append(element("p", "at-conversations__empty", query ? words.nothing.replace("{}", query) : words.none));
    }
  }

  input.addEventListener("input", draw);
  draw();
  return {
    update(next) {
      state = { ...state, ...next };
      draw();
    },
    search(text) {
      input.value = text;
      draw();
    },
  };
}

// ---------------------------------------------------------------- log

/// `LogView`'s counterpart: `lines` are `{ key, message, time, level, source }`, oldest first,
/// with `level` one of `"error"`, `"warn"`, `"info"`, `"debug"`, `"trace"`. A copy of a
/// selection in it gives each record touched on a line of its own, its parts as a terminal
/// writes them: `12s WARN app::audio: lost the device`, the source in full where the column cuts
/// it. Returns `{ push(line), update(lines) }`.
export function logView(root, { lines = [] } = {}) {
  root.classList.add("at-log");
  const row = (line) => {
    const node = element("div", "at-log__line");
    if (line.key != null) node.dataset.key = line.key;
    if (line.time != null) node.append(element("span", "at-log__time", line.time));
    if (line.level) {
      const level = element("span", "at-log__level", line.level.toUpperCase());
      level.dataset.level = line.level;
      node.append(level);
    }
    if (line.source != null) {
      const source = element("span", "at-log__source", line.source);
      source.title = line.source;
      node.append(source);
    }
    node.append(element("span", "at-log__message", line.message ?? ""));
    return node;
  };
  const update = (next) => root.replaceChildren(...next.map(row));
  update(lines);
  root.addEventListener("copy", (event) => {
    const selection = document.getSelection();
    if (!selection || selection.isCollapsed || selection.rangeCount === 0) return;
    const range = selection.getRangeAt(0);
    // The selected part of one piece of a record.
    const part = (node) => {
      if (!range.intersectsNode(node)) return null;
      const piece = document.createRange();
      piece.selectNodeContents(node);
      if (range.compareBoundaryPoints(Range.START_TO_START, piece) > 0) {
        piece.setStart(range.startContainer, range.startOffset);
      }
      if (range.compareBoundaryPoints(Range.END_TO_END, piece) < 0) {
        piece.setEnd(range.endContainer, range.endOffset);
      }
      const text = piece.toString();
      return text === "" ? null : text;
    };
    const copied = [];
    for (const line of root.querySelectorAll(".at-log__line")) {
      let text = "";
      let pending = "";
      for (const [selector, after] of [["time", " "], ["level", " "], ["source", ": "], ["message", ""]]) {
        const node = line.querySelector(`.at-log__${selector}`);
        const piece = node && part(node);
        if (node && !piece && text === "") pending = "";
        if (piece) {
          text += (text === "" ? "" : pending) + piece;
        }
        if (node) pending = text === "" ? "" : after;
      }
      if (text !== "") copied.push(text);
    }
    if (copied.length === 0) return;
    event.clipboardData.setData("text/plain", copied.join("\n"));
    event.preventDefault();
  });
  return {
    push(line) {
      const near = root.scrollHeight - root.scrollTop - root.clientHeight <= TAIL_SLACK;
      root.append(row(line));
      if (near) root.scrollTop = root.scrollHeight;
    },
    update,
  };
}

/// A menu opened at a point, as `ContextMenu` is in gpui: `contextMenu({ x, y, title, items,
/// minWidth, onClose })`. `items` are `{ label, icon, shortcut, description, checked, danger,
/// disabled, onSelect }`, `"separator"` or `{ heading }`. It lays itself over the page at
/// `x`, `y` (client coordinates), moves in from the window's edges and scrolls when taller than
/// the window, focuses its first row, moves with the arrow keys, Home and End, and closes on
/// Escape, a press outside it, or a chosen row (after calling its `onSelect`). Returns `{ element,
/// close }`; `onClose` runs once, however it closed.
export function contextMenu({ x = 0, y = 0, title, items = [], minWidth, onClose } = {}) {
  const menu = element("div", "at-menu at-context-menu");
  menu.setAttribute("role", "menu");
  if (minWidth) menu.style.minWidth = `${minWidth}px`;
  if (title) menu.append(element("div", "at-context-menu__title", title));
  const rows = [];
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    document.removeEventListener("pointerdown", outside, true);
    menu.remove();
    onClose?.();
  };
  const outside = (event) => {
    if (!menu.contains(event.target)) close();
  };
  const normalized = [];
  for (const item of items) {
    if (item === "separator") {
      const prev = normalized[normalized.length - 1];
      if (prev && prev !== "separator" && !prev.heading) normalized.push(item);
      continue;
    }
    normalized.push(item);
  }
  while (normalized[normalized.length - 1] === "separator") normalized.pop();
  for (const item of normalized) {
    if (item === "separator") {
      menu.append(element("div", "at-menu-separator"));
      continue;
    }
    if (item.heading) {
      menu.append(element("div", "at-context-menu__heading", item.heading));
      continue;
    }
    const row = element("button", "at-menu-item");
    row.setAttribute("role", item.checked === undefined ? "menuitem" : "menuitemcheckbox");
    if (item.checked !== undefined) row.setAttribute("aria-checked", String(Boolean(item.checked)));
    if (item.danger) row.classList.add("at-menu-item--danger");
    row.disabled = Boolean(item.disabled);
    const check = element("span", "at-menu-item__check");
    if (item.checked) check.append(icon("check"));
    row.append(check);
    if (item.icon) row.append(icon(item.icon));
    if (item.description) {
      row.classList.add("at-menu-item--described");
      const text = element("span", "at-menu-item__text");
      text.append(element("span", "", item.label), element("span", "at-menu-item__description", item.description));
      row.append(text);
    } else {
      const label = element("span", "at-context-menu__label", item.label);
      row.append(label);
    }
    if (item.shortcut) row.append(element("span", "at-context-menu__shortcut", item.shortcut));
    if (item.swatch) {
      const swatch = element("span", "at-menu-item__swatch");
      swatch.style.backgroundColor = item.swatch;
      row.append(swatch);
    }
    row.addEventListener("click", () => {
      item.onSelect?.();
      close();
    });
    rows.push(row);
    menu.append(row);
  }
  menu.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    const live = rows.filter((row) => !row.disabled);
    if (!live.length) return;
    const at = live.indexOf(document.activeElement);
    const to = {
      ArrowDown: live[(at + 1) % live.length],
      ArrowUp: live[(at - 1 + live.length) % live.length],
      Home: live[0],
      End: live[live.length - 1],
    }[event.key];
    if (to) {
      event.preventDefault();
      to.focus();
    }
  });
  document.body.append(menu);
  const margin = 8;
  menu.style.maxHeight = `${innerHeight - margin * 2}px`;
  const box = menu.getBoundingClientRect();
  const originOnAxis = (anchor, extent, viewport) => {
    const maxOrigin = Math.max(margin, viewport - margin - extent);
    const after = Math.max(0, viewport - margin - anchor);
    const before = Math.max(0, anchor - margin);
    if (extent <= after) return Math.min(Math.max(anchor, margin), maxOrigin);
    if (extent <= before) return Math.min(Math.max(anchor - extent, margin), maxOrigin);
    return Math.min(Math.max(anchor, margin), maxOrigin);
  };
  menu.style.left = `${originOnAxis(x, box.width, innerWidth)}px`;
  menu.style.top = `${originOnAxis(y, box.height, innerHeight)}px`;
  rows.find((row) => !row.disabled)?.focus();
  setTimeout(() => document.addEventListener("pointerdown", outside, true));
  return { element: menu, close };
}

/// The document's past, as `VersionList` and `VersionRow` are in gpui: `versionList(root, {
/// sections, selected, empty, error })`. `sections` are `{ title, rows }`; a row is `{ id, title,
/// when, detail, note, changesTitle, changes, failed, actions, trailing }`, where `actions` (shown
/// while the row is selected) and `trailing` (always shown) are `{ label, value, icon, pressed }`.
/// A press on a row fires `atelier:version-select` with `{ id }` (null when it closes the row);
/// a press on an action fires `atelier:version-action` with `{ id, value }`. Returns `update`
/// and `select`.
export function versionList(root, { sections = [], selected = null, empty = "", error = "" } = {}) {
  root.classList.add("at-version-list");
  let state = { sections, selected, empty, error };
  const fire = (name, detail) => root.dispatchEvent(new CustomEvent(name, { bubbles: true, detail }));
  const button = (row, action) => {
    const b = element("button", "at-button at-button--sm");
    if (action.icon) b.append(icon(action.icon));
    b.append(action.label);
    if (action.pressed !== undefined) b.setAttribute("aria-pressed", String(Boolean(action.pressed)));
    b.addEventListener("click", (event) => {
      event.stopPropagation();
      fire("atelier:version-action", { id: row.id, value: action.value ?? action.label });
    });
    return b;
  };
  const render = () => {
    root.replaceChildren();
    for (const section of state.sections) {
      if (!section.rows?.length) continue;
      root.append(element("div", "at-version-list__caption", section.title));
      for (const row of section.rows) {
        const chosen = row.id === state.selected;
        const item = element("div", "at-version");
        if (chosen) item.dataset.selected = "";
        const head = element("div", "at-version__head");
        const selectable = row.selectable !== false && !(row.trailing?.length && !row.changes && !row.actions);
        if (selectable) {
          head.tabIndex = 0;
          head.setAttribute("role", "button");
          head.setAttribute("aria-expanded", String(chosen));
          const choose = () => {
            state.selected = chosen ? null : row.id;
            render();
            fire("atelier:version-select", { id: state.selected });
          };
          head.addEventListener("click", choose);
          head.addEventListener("keydown", (event) => {
            if (event.key === "Enter" || event.key === " ") {
              event.preventDefault();
              choose();
            }
          });
        }
        const text = element("div", "at-version__text");
        const line = element("div", "at-version__title-line");
        line.append(element("span", "at-version__title", row.title));
        if (row.when) line.append(element("span", "at-version__when", row.when));
        text.append(line);
        if (row.detail) text.append(element("div", "at-version__detail", row.detail));
        if (row.note) text.append(element("div", "at-version__note", `“${row.note}”`));
        head.append(text);
        if (row.trailing?.length) {
          const trailing = element("div", "at-version__trailing");
          trailing.append(...row.trailing.map((action) => button(row, action)));
          head.append(trailing);
        }
        item.append(head);
        if (chosen && (row.changes?.length || row.actions?.length)) {
          const body = element("div", "at-version__body");
          if (row.changes?.length && row.changesTitle) body.append(element("div", "at-version__caption", row.changesTitle));
          for (const change of row.changes || []) {
            const line = element("div", "at-version__change", change);
            if (row.failed) line.dataset.failed = "";
            body.append(line);
          }
          if (row.actions?.length) {
            const actions = element("div", "at-version__actions");
            actions.append(...row.actions.map((action) => button(row, action)));
            body.append(actions);
          }
          item.append(body);
        }
        root.append(item);
      }
    }
    if (state.error) root.append(element("div", "at-version-list__error", state.error));
    if (!root.querySelector(".at-version") && !state.error && state.empty) {
      root.append(element("div", "at-version-list__empty", state.empty));
    }
  };
  render();
  return {
    update(next) {
      state = { ...state, ...next };
      render();
    },
    select(id) {
      state.selected = id;
      render();
    },
  };
}

/// A strip that holds a state until it stops being so, as `Banner` is in gpui: `banner({ message,
/// tone, icon, actions, dismissible })` returns a `.at-banner` element (`data-tone`). `actions`
/// are `{ label, onClick }`; with `dismissible` it carries a close button that removes it and
/// fires `atelier:dismiss`.
export function banner({ message, tone = "neutral", icon: iconName, actions = [], dismissible = false, labels = {} } = {}) {
  const root = element("div", "at-banner");
  root.setAttribute("role", tone === "danger" || tone === "warning" ? "alert" : "status");
  root.dataset.tone = tone;
  const mark = iconName || { success: "check", warning: "alert", danger: "alert", agent: "sparkles" }[tone];
  if (mark) root.append(icon(mark));
  root.append(element("span", "at-banner__message", message));
  for (const action of actions) {
    const b = element("button", "at-button at-button--sm", action.label);
    b.addEventListener("click", (event) => action.onClick?.(event));
    root.append(b);
  }
  if (dismissible) {
    const close = element("button", "at-button at-button--sm at-button--ghost at-button--icon");
    close.setAttribute("aria-label", labels.dismiss || "Dismiss");
    close.dataset.tooltip = labels.dismiss || "Dismiss";
    close.append(icon("close"));
    close.addEventListener("click", () => {
      root.dispatchEvent(new CustomEvent("atelier:dismiss", { bubbles: true }));
      root.remove();
    });
    root.append(close);
  }
  return root;
}

/// A region that takes files dragged in from the desktop, as `DropZone` is in gpui:
/// `dropZone(element, { accepts: ["wav", "flac"], hint, onDrop({ accepted, rejected }) })`.
/// While files are dragged over it the element carries `data-over` and lights; a browser cannot
/// read a dragged file's name before the drop, so the split by extension happens on drop (a Tauri
/// app knows the paths from its `drag-enter` event and can set `data-refused` itself). Returns a
/// function that unhooks it.
export function dropZone(root, { accepts = [], hint, onDrop } = {}) {
  root.classList.add("at-drop-zone");
  if (hint) root.dataset.hint = hint;
  const reads = (name) => {
    if (!accepts.length) return true;
    const extension = name.includes(".") ? name.split(".").pop().toLowerCase() : "";
    return accepts.some((accepted) => accepted.replace(/^\./, "").toLowerCase() === extension);
  };
  let depth = 0;
  const hasFiles = (event) => [...(event.dataTransfer?.types || [])].includes("Files");
  const enter = (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    depth += 1;
    root.dataset.over = "";
  };
  const over = (event) => {
    if (hasFiles(event)) event.preventDefault();
  };
  const leave = () => {
    depth = Math.max(0, depth - 1);
    if (!depth) delete root.dataset.over;
  };
  const drop = (event) => {
    if (!hasFiles(event)) return;
    event.preventDefault();
    depth = 0;
    delete root.dataset.over;
    const files = [...event.dataTransfer.files];
    const accepted = files.filter((file) => reads(file.name));
    const rejected = files.filter((file) => !reads(file.name));
    onDrop?.({ accepted, rejected });
    root.dispatchEvent(new CustomEvent("atelier:drop", { bubbles: true, detail: { accepted, rejected } }));
  };
  const events = { dragenter: enter, dragover: over, dragleave: leave, drop };
  for (const [name, handler] of Object.entries(events)) root.addEventListener(name, handler);
  return () => {
    for (const [name, handler] of Object.entries(events)) root.removeEventListener(name, handler);
    root.classList.remove("at-drop-zone");
  };
}

/// The last `max` characters of a path, with an ellipsis in front when it is cut: the end is
/// where the file's name is. As `path_tail` is in gpui.
export function pathTail(path, max = 64) {
  const chars = [...path];
  return chars.length <= max ? path : "…" + chars.slice(chars.length - (max - 1)).join("");
}

/// One outside program the app runs or talks to, as `ServiceRow` is in gpui:
/// `serviceRow({ name, description, state, tone, version, busy, actions: [{ label, onClick,
/// disabled }], trailing, content, message, failed, problems: [{ title, detail }] })`. `trailing`
/// and `content` are elements (an `updateNotice`, a `pathField`).
export function serviceRow({ name, description, state, tone = "neutral", version, busy = false, actions = [], trailing, content, message, failed = false, problems = [] } = {}) {
  const root = element("div", "at-service-row");
  const head = element("div", "at-service-row__name");
  head.append(element("span", "at-service-row__title", name));
  if (trailing) head.append(trailing);
  root.append(head);
  if (description) root.append(element("p", "at-service-row__description", description));
  if (state) {
    const line = element("div", "at-service-row__state");
    line.dataset.tone = tone;
    if (busy) line.append(element("span", "at-spinner"));
    else line.append(element("span", "at-status-dot"));
    line.append(element("span", "at-service-row__state-text", state));
    if (version) line.append(element("span", "at-service-row__version", version));
    root.append(line);
  }
  if (content) root.append(content);
  if (actions.length) {
    const row = element("div", "at-service-row__actions");
    for (const action of actions) {
      const b = element("button", "at-button at-button--sm", action.label);
      b.disabled = !!action.disabled;
      b.addEventListener("click", (event) => action.onClick?.(event));
      row.append(b);
    }
    root.append(row);
  }
  if (message) {
    const said = element("p", "at-service-row__message", message);
    if (failed) said.dataset.failed = "";
    root.append(said);
  }
  for (const problem of problems) {
    const box = element("div", "at-service-row__problem");
    box.append(element("p", "at-service-row__problem-title", problem.title), element("pre", "at-service-row__problem-detail", problem.detail));
    root.append(box);
  }
  return root;
}

/// The path of an executable or a folder, with Choose and Clear, as `PathField` is in gpui:
/// `pathField({ path, placeholder, onChoose, onClear, labels: { choose, clear, notSet } })`.
/// Returns the element; `element.setPath(path)` changes what it shows.
export function pathField({ path, placeholder, onChoose, onClear, labels = {} } = {}) {
  const root = element("div", "at-path-field");
  const text = element("span", "at-path-field__path");
  root.append(text);
  if (onChoose) {
    const choose = element("button", "at-button at-button--sm", labels.choose || "Choose…");
    choose.addEventListener("click", (event) => onChoose(event));
    root.append(choose);
  }
  let clear;
  if (onClear) {
    clear = element("button", "at-button at-button--sm at-button--ghost", labels.clear || "Clear");
    clear.addEventListener("click", (event) => onClear(event));
    root.append(clear);
  }
  root.setPath = (next) => {
    path = next;
    // Left-to-right marks keep the slashes in place under the field's right-to-left overflow.
    text.textContent = path ? `\u200e${pathTail(path)}\u200e` : placeholder || labels.notSet || "Not set";
    text.toggleAttribute("data-empty", !path);
    if (path) text.title = path;
    else text.removeAttribute("title");
    if (clear) clear.hidden = !path;
  };
  root.setPath(path);
  return root;
}

/// A newer version of an outside program and the way to get it, as `UpdateNotice` is in gpui:
/// `updateNotice({ version, state: "available" | "running" | "done" | "failed", command, onUpdate,
/// labels })`. Returns the element; `element.setState(state)` moves it along.
export function updateNotice({ version, state = "available", command, onUpdate, labels = {} } = {}) {
  const root = element("div", "at-update-notice");
  root.setState = (next) => {
    state = next;
    root.replaceChildren();
    root.dataset.state = state;
    if (state === "running") {
      root.append(element("span", "at-spinner"), element("span", "at-muted", labels.updating || "Updating…"));
    } else if (state === "done") {
      root.append(element("span", "at-badge at-badge--success", labels.updated || "Updated"));
    } else if (state === "failed") {
      root.append(element("span", "at-badge at-badge--danger", labels.failed || "Update failed"));
    } else {
      root.append(element("span", "at-badge at-badge--accent", (labels.available || "{} available").replace("{}", version)));
      const b = element("button", "at-button at-button--sm at-button--primary");
      b.append(icon("arrow-up"), document.createTextNode(labels.update || "Update"));
      if (command) b.dataset.tooltip = command;
      b.addEventListener("click", (event) => onUpdate?.(event));
      root.append(b);
    }
  };
  root.setState(state);
  return root;
}

/// Stars from none to `max`, as `Rating` is in gpui: `rating(element, { value, max: 5, label,
/// disabled, onChange })`. A press sets it at once, and pressing the star it ends at clears it;
/// the arrows step it, Home clears it and End fills it. Fires `atelier:rate` with `{ value }`.
/// Returns `set(value)` and `value()`.
export function rating(root, { value = 0, max = 5, label, disabled = false, onChange } = {}) {
  root.classList.add("at-rating");
  root.setAttribute("role", "slider");
  root.setAttribute("aria-valuemin", "0");
  root.setAttribute("aria-valuemax", String(max));
  if (label) root.setAttribute("aria-label", label);
  if (disabled) root.setAttribute("aria-disabled", "true");
  else root.tabIndex = 0;
  const stars = [];
  for (let star = 1; star <= max; star += 1) {
    const cell = element("span", "at-rating__star");
    cell.dataset.star = String(star);
    stars.push(cell);
  }
  root.replaceChildren(...stars);
  const draw = (shown) => {
    stars.forEach((cell, index) => {
      const filled = index < shown;
      if (cell.dataset.filled === String(filled)) return;
      cell.dataset.filled = String(filled);
      cell.replaceChildren(icon(filled ? "star" : "star-outline"));
    });
  };
  const set = (next) => {
    value = Math.max(0, Math.min(max, next));
    root.setAttribute("aria-valuenow", String(value));
    if (label) root.dataset.tooltip = `${label}: ${value}/${max}`;
    draw(value);
    onChange?.(value);
    root.dispatchEvent(new CustomEvent("atelier:rate", { bubbles: true, detail: { value } }));
  };
  value = Math.max(0, Math.min(max, value));
  root.setAttribute("aria-valuenow", String(value));
  draw(value);
  if (!disabled) {
    root.addEventListener("click", (event) => {
      const cell = event.target.closest(".at-rating__star");
      if (!cell) return;
      const star = Number(cell.dataset.star);
      set(star === value ? 0 : star);
    });
    root.addEventListener("pointerover", (event) => {
      const cell = event.target.closest(".at-rating__star");
      if (cell) draw(Number(cell.dataset.star));
    });
    root.addEventListener("pointerleave", () => draw(value));
    root.addEventListener("keydown", (event) => {
      const to = { ArrowLeft: value - 1, ArrowDown: value - 1, ArrowRight: value + 1, ArrowUp: value + 1, Home: 0, End: max }[event.key];
      if (to === undefined) return;
      event.preventDefault();
      set(to);
    });
  }
  return { set, value: () => value };
}

/// How far the pointer must travel before a press is a drag, as `DRAG_THRESHOLD` is in gpui.
export const DRAG_THRESHOLD = 3;

/// Whether the pointer has moved from `from` to `to` (`{ x, y }`) far enough to mean a drag.
export function pastDragThreshold(from, to) {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  return dx * dx + dy * dy >= DRAG_THRESHOLD * DRAG_THRESHOLD;
}

/// What a wheel event asks for, as `wheel_intent` is in gpui: "zoom" with Ctrl or Alt (a
/// trackpad pinch arrives as Ctrl-wheel in browsers), "across" with Shift, otherwise "scroll".
export function wheelIntent(event) {
  if (event.ctrlKey || event.altKey) return "zoom";
  if (event.shiftKey) return "across";
  return "scroll";
}

/// The ratio one wheel step zooms by.
export const ZOOM_STEP = 1.12;

/// One zoom step for a wheel event's `deltaY`: in for a turn up, out for a turn down, `null` for
/// none (the stationary event a trackpad sends at the end of a gesture).
export function zoomFactor(deltaY) {
  if (!Number.isFinite(deltaY) || deltaY === 0) return null;
  return deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
}

/// A scale on a logarithmic track with its percentage, as `ZoomSlider` is in gpui:
/// `zoomSlider(element, { scale, min: 0.5, max: 2.5, label, onChange })`. Returns `set(scale)`.
export function zoomSlider(root, { scale = 1, min = 0.5, max = 2.5, label, onChange } = {}) {
  root.classList.add("at-zoom");
  const toFraction = (value) => Math.min(1, Math.max(0, Math.log(value / min) / Math.log(max / min)));
  const toScale = (fraction) => Math.min(max, Math.max(min, min * Math.pow(max / min, fraction)));
  const slider = element("input", "at-slider");
  Object.assign(slider, { type: "range", min: "0", max: "1", step: "0.001" });
  if (min <= 1 && 1 <= max) slider.dataset.default = String(toFraction(1));
  if (label) slider.setAttribute("aria-label", label);
  const readout = element("output", "at-zoom__readout");
  root.replaceChildren(...(label ? [element("span", "at-zoom__label", label)] : []), slider, readout);
  const show = () => {
    readout.textContent = `${Math.round(scale * 100)} %`;
  };
  slider.value = String(toFraction(scale));
  show();
  slider.addEventListener("input", () => {
    scale = toScale(Number(slider.value));
    show();
    onChange?.(scale);
    root.dispatchEvent(new CustomEvent("atelier:zoom", { bubbles: true, detail: { scale } }));
  });
  hydrate(root);
  return {
    set(next) {
      scale = Math.min(max, Math.max(min, next));
      slider.value = String(toFraction(scale));
      slider.dispatchEvent(new Event("input"));
    },
  };
}

/// A mode that is on, which a press turns off, as `ModeChip` is in gpui:
/// `modeChip({ label, tone: "accent", icon, tooltip, onReset })`. The chip removes itself on
/// the press and fires `atelier:mode-reset`.
export function modeChip({ label, tone = "accent", icon: iconName, tooltip = "Turn off", onReset } = {}) {
  const chip = element("button", `at-badge at-badge--${tone} at-mode-chip`);
  chip.type = "button";
  chip.dataset.tooltip = tooltip;
  if (iconName) chip.append(icon(iconName));
  chip.append(label);
  const close = icon("close");
  close.classList.add("at-mode-chip__close");
  chip.append(close);
  chip.addEventListener("click", (event) => {
    onReset?.(event);
    chip.dispatchEvent(new CustomEvent("atelier:mode-reset", { bubbles: true }));
    chip.remove();
  });
  return chip;
}

/// A titled group holding only the rows in use, with an Add menu for the rest, as
/// `AddableGroup` is in gpui: `addableGroup(element, { title, rows, offers, addLabel, empty,
/// onAdd(index), onRemove(index), labels })`. `rows` are elements or strings; `offers` are
/// labels or `{ label, description }`. Returns `update({ rows, offers })` for the next state.
export function addableGroup(root, { title, rows = [], offers = [], addLabel, empty, onAdd, onRemove, labels = {} } = {}) {
  root.classList.add("at-addable");
  const head = element("div", "at-addable__head");
  head.append(element("span", "at-addable__title", title));
  const add = element("button", "at-button at-button--ghost at-button--sm");
  add.type = "button";
  add.append(icon("plus"), addLabel || labels.add || "Add");
  head.append(add);
  const body = element("div", "at-addable__rows");
  root.replaceChildren(head, body);
  let open = null;
  add.addEventListener("click", () => {
    if (open) return open.close();
    const box = add.getBoundingClientRect();
    open = contextMenu({
      x: box.left,
      y: box.bottom + 4,
      items: offers.map((offer, index) => {
        const { label, description } = typeof offer === "string" ? { label: offer } : offer;
        return { label, description, onSelect: () => onAdd?.(index) };
      }),
      onClose: () => {
        open = null;
      },
    });
  });
  const update = (next = {}) => {
    ({ rows = rows, offers = offers } = next);
    add.disabled = offers.length === 0;
    body.replaceChildren();
    rows.forEach((row, index) => {
      const line = element("div", "at-addable__row");
      const content = typeof row === "string" ? element("span", "", row) : row;
      content.classList.add("at-addable__content");
      line.append(content);
      if (onRemove) {
        const remove = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
        remove.type = "button";
        remove.dataset.tooltip = labels.remove || "Remove";
        remove.setAttribute("aria-label", labels.remove || "Remove");
        remove.append(icon("minus"));
        remove.addEventListener("click", () => onRemove(index));
        line.append(remove);
      }
      body.append(line);
    });
    if (!rows.length && empty) body.append(element("p", "at-addable__empty", empty));
    hydrate(body);
  };
  update();
  return { update };
}

/// The theme's heat ramp read from the page's tokens, as `[r, g, b, a]` stops (0–255).
function heatRamp(root) {
  const probe = document.createElement("canvas").getContext("2d");
  const style = getComputedStyle(root);
  const stops = [];
  for (let index = 0; ; index += 1) {
    const value = style.getPropertyValue(`--at-heat-${index}`).trim();
    if (!value) break;
    probe.clearRect(0, 0, 1, 1);
    probe.fillStyle = value;
    probe.fillRect(0, 0, 1, 1);
    stops.push([...probe.getImageData(0, 0, 1, 1).data]);
  }
  return stops.length > 1 ? stops : [[0, 0, 0, 255], [255, 255, 255, 255]];
}

/// The colour of `value` (0 to 1) on a heat ramp from `heatRamp`, as `heat_color` is in gpui.
function heatAt(ramp, value) {
  const scaled = Math.min(1, Math.max(0, value)) * (ramp.length - 1);
  const index = Math.min(Math.floor(scaled), ramp.length - 2);
  const t = scaled - index;
  return ramp[index].map((channel, at) => Math.round(channel + (ramp[index + 1][at] - channel) * t));
}

/// The names of the twelve pitch classes, from C.
export const PITCH_CLASSES = ["C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B"];

/// Which of the twelve notes are sounding, as `viz::ChromaWheel` is in gpui:
/// `chromaWheel(canvas, { rings, loudest, fifths })` draws `rings` (each twelve levels 0–1, C
/// first; oldest at the hub, newest on the rim) on a `<canvas class="at-chroma-wheel">`. Returns
/// `draw({ rings, loudest, fifths })` for the next frame.
export function chromaWheel(canvas, options = {}) {
  canvas.classList.add("at-chroma-wheel");
  let state = { rings: [], loudest: null, fifths: false, ...options };
  const draw = (next = {}) => {
    state = { ...state, ...next };
    const ratio = window.devicePixelRatio || 1;
    const { width, height } = canvas.getBoundingClientRect();
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    const context = canvas.getContext("2d");
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.clearRect(0, 0, width, height);
    const ramp = heatRamp(canvas);
    const style = getComputedStyle(canvas);
    const margin = 18;
    const radius = Math.max(8, Math.min(width, height) / 2 - margin);
    const hub = radius * 0.22;
    const cx = width / 2;
    const cy = height / 2;
    const rings = state.rings.length ? state.rings : [new Array(12).fill(0)];
    const step = (radius - hub) / rings.length;
    const position = (pitch) => (state.fifths ? (pitch * 7) % 12 : pitch % 12);
    const angle = (at) => (at / 12) * Math.PI * 2 - Math.PI / 2;
    const half = (Math.PI / 12) * 0.9;
    rings.forEach((levels, ring) => {
      const inner = hub + step * ring;
      const outer = inner + Math.max(step - 0.6, step * 0.5);
      levels.forEach((level, pitch) => {
        const middle = angle(position(pitch));
        const [r, g, b, a] = heatAt(ramp, level);
        context.fillStyle = `rgba(${r}, ${g}, ${b}, ${a / 255})`;
        context.beginPath();
        context.arc(cx, cy, outer, middle - half, middle + half);
        context.arc(cx, cy, inner, middle + half, middle - half, true);
        context.closePath();
        context.fill();
      });
    });
    context.font = `${style.getPropertyValue("--at-size-xs") || "11px"} ${style.fontFamily}`;
    context.textAlign = "center";
    context.textBaseline = "middle";
    PITCH_CLASSES.forEach((name, pitch) => {
      const at = angle(position(pitch));
      context.fillStyle = style.getPropertyValue(state.loudest === pitch ? "--at-text" : "--at-text-faint");
      context.fillText(name, cx + (radius + margin * 0.55) * Math.cos(at), cy + (radius + margin * 0.55) * Math.sin(at));
    });
  };
  draw();
  return { draw };
}

/// A scrolling spectrum over time, as `viz::Spectrogram` is in gpui:
/// `spectrogram(canvas, { rows, columns })` returns `push(levels)` (band levels 0–1, lowest
/// first; the newest column goes on the right and the picture moves left) and `clear()`.
export function spectrogram(canvas, { rows = 96, columns = 180 } = {}) {
  canvas.classList.add("at-spectrogram");
  canvas.width = columns;
  canvas.height = rows;
  const context = canvas.getContext("2d");
  let ramp = heatRamp(canvas);
  const background = () => {
    const [r, g, b, a] = heatAt(ramp, 0);
    context.fillStyle = `rgba(${r}, ${g}, ${b}, ${a / 255})`;
    context.fillRect(0, 0, columns, rows);
  };
  background();
  const column = context.createImageData(1, rows);
  return {
    push(levels) {
      context.drawImage(canvas, -1, 0);
      for (let row = 0; row < rows; row += 1) {
        const [r, g, b, a] = heatAt(ramp, levels[rows - 1 - row] ?? 0);
        column.data.set([r, g, b, a], row * 4);
      }
      context.putImageData(column, columns - 1, 0);
    },
    clear() {
      ramp = heatRamp(canvas);
      background();
    },
  };
}

/// What a run cost, as `agent::RunCost` is in gpui: `runCost({ elapsed, running, input, output,
/// breakdown, tools, labels })` makes `<span class="at-run-cost">1:24 · 14k tok</span>` with the
/// split of tokens and top tool timings in its tooltip, and an optional model/tools/other line.
/// `elapsed` and breakdown/tool durations are in seconds. Returns the element; `element.update(..)`
/// moves it on.
export function runCost({ elapsed = 0, running = false, input, output, breakdown, tools = [], labels = {} } = {}) {
  const root = element("span", "at-run-cost");
  const head = element("span", "at-run-cost__head");
  const split = element("span", "at-run-cost__breakdown");
  root.append(head);
  const exact = (count) => count.toLocaleString("en-US");
  const fmtTiming = (sec) => (sec < 1 ? `${Math.round(sec * 1000)}ms` : sec < 60 ? `${sec.toFixed(1)}s` : formatElapsed(sec));
  root.update = (next = {}) => {
    ({ elapsed = elapsed, running = running, input = input, output = output, breakdown = breakdown, tools = tools } = next);
    let text = formatElapsed(elapsed);
    if (input != null && output != null) {
      text += ` · ${formatCount(input + output)} tok`;
    }
    const tips = [];
    if (input != null && output != null) {
      tips.push((labels.tokensInOut || "{} tokens in · {} out").replace("{}", exact(input)).replace("{}", exact(output)));
    }
    const sorted = [...(tools || [])].sort((a, b) => (b.elapsed || 0) - (a.elapsed || 0));
    for (const entry of sorted.slice(0, 6)) {
      tips.push(`${entry.name} ×${entry.calls ?? 1} · ${fmtTiming(entry.elapsed || 0)}`);
    }
    if (tips.length) root.dataset.tooltip = tips.join("\n");
    else delete root.dataset.tooltip;
    head.textContent = text;
    if (breakdown) {
      const m = breakdown.model || 0;
      const t = breakdown.tools || 0;
      const o = breakdown.other ?? Math.max(0, (breakdown.total ?? elapsed) - m - t);
      const total = m + t + o;
      if (total > 0) {
        const names = labels.timingBreakdown || ["Model", "Tools", "Other"];
        const parts = [m, t, o].map((d, i) => `${names[i]} ${fmtTiming(d)} (${Math.round((d * 100) / total)}%)`);
        split.textContent = parts.join(" · ");
        if (!split.parentNode) root.append(split);
      } else if (split.parentNode) {
        split.remove();
      }
    } else if (split.parentNode) {
      split.remove();
    }
    root.toggleAttribute("data-running", running);
  };
  root.update();
  return root;
}

/// Structured production report for a generated card, as `agent::RunReport` is in gpui:
/// `runReport({ title, issues, failedTools, labels })` where each issue is
/// `{ kind: "unmet" | "substituted", requested, actual, reason }` and each failed tool is
/// `{ name, count }`. Returns an element (empty when there is nothing to report).
export function runReport({ title, issues = [], failedTools = [], labels = {} } = {}) {
  const root = element("div", "at-run-report");
  const failures = failedTools.filter((t) => (t.count || 0) > 0);
  if (!issues.length && !failures.length) {
    root.hidden = true;
    return root;
  }
  const hasUnmet = issues.some((issue) => issue.kind === "unmet");
  root.toggleAttribute("data-unmet", hasUnmet);
  const head = element("div", "at-run-report__head");
  head.append(icon(hasUnmet ? "alert" : "info"), title || labels.productionReport || "Production report");
  root.append(head);
  if (issues.length) {
    const list = element("div", "at-run-report__issues");
    for (const issue of issues) {
      const unmet = issue.kind === "unmet";
      const row = element("div", "at-run-report__issue");
      row.dataset.kind = unmet ? "unmet" : "substituted";
      const tag = unmet ? labels.unmet || "Unmet" : labels.substitution || "Substitution";
      row.append(icon(unmet ? "alert" : "info"), `${tag} · ${issue.requested} → ${issue.actual} (${issue.reason})`);
      list.append(row);
    }
    root.append(list);
  }
  if (failures.length) {
    const summary = failures.map((t) => `${t.name} ×${t.count}`).join(", ");
    root.append(element("div", "at-run-report__failed", `${labels.failedTools || "Tool retries"} · ${summary}`));
  }
  return root;
}

/// Computes the signed index delta to move `held` onto `over` (or the end when `over == null`),
/// matching `atelier::reorder_delta`.
export function reorderDelta(chain, held, over) {
  const from = chain.indexOf(held);
  if (from < 0) return null;
  const to = over == null ? chain.length - 1 : chain.indexOf(over);
  if (to < 0 || to === from) return null;
  return to - from;
}

/// Ordered processing slots with per-slot bypass, drag-and-drop reorder and inline disclosure,
/// as `ChainList` / `ChainSlot` are in gpui.
export function chainList(root, { slots = [], addLabel, empty, onToggleOpen, onToggleEnabled, onReorder, onAdd, labels = {} } = {}) {
  root.classList.add("at-chain");
  let dragged = null;
  const render = (next = {}) => {
    ({ slots = slots, addLabel = addLabel, empty = empty } = next);
    const nodes = [];
    const indices = slots.map((_, i) => i);
    slots.forEach((slot, index) => {
      const card = element("div", "at-chain__slot");
      card.toggleAttribute("data-open", Boolean(slot.open));
      card.toggleAttribute("data-bypassed", slot.enabled === false);
      if (onReorder) {
        card.draggable = true;
        card.addEventListener("dragstart", (event) => {
          dragged = index;
          event.dataTransfer?.setData("text/plain", String(index));
        });
        card.addEventListener("dragover", (event) => {
          if (dragged == null || dragged === index) return;
          event.preventDefault();
          card.setAttribute("data-drop-over", "");
        });
        card.addEventListener("dragleave", () => card.removeAttribute("data-drop-over"));
        card.addEventListener("drop", (event) => {
          event.preventDefault();
          card.removeAttribute("data-drop-over");
          if (dragged == null) return;
          const delta = reorderDelta(indices, dragged, index);
          const from = dragged;
          dragged = null;
          if (delta != null) {
            onReorder(from, delta);
            root.dispatchEvent(new CustomEvent("atelier:chain-reorder", { bubbles: true, detail: { from, delta } }));
          }
        });
        card.addEventListener("dragend", () => (dragged = null));
      }
      const header = element("div", "at-chain__header");
      if (onToggleEnabled) {
        const bypass = element("button", "at-chain__bypass");
        bypass.type = "button";
        bypass.dataset.tooltip = slot.enabled === false ? labels.enable || "Enable" : labels.bypass || "Bypass";
        bypass.append(element("span", "at-chain__bypass-dot"));
        bypass.addEventListener("click", (event) => {
          event.stopPropagation();
          onToggleEnabled(index, slot.enabled === false);
        });
        header.append(bypass);
      }
      const toggle = element("button", "at-chain__toggle");
      toggle.type = "button";
      toggle.setAttribute("aria-expanded", String(Boolean(slot.open)));
      toggle.append(icon("chevron-right"), element("span", "at-chain__name", slot.label));
      toggle.addEventListener("click", () => onToggleOpen?.(index, !slot.open));
      header.append(toggle);
      if (slot.actions) header.append(...slot.actions);
      card.append(header);
      if (slot.open && slot.body) {
        const body = element("div", "at-chain__body");
        body.append(typeof slot.body === "string" ? document.createTextNode(slot.body) : slot.body);
        card.append(body);
      }
      nodes.push(card);
    });
    if (!slots.length && empty) nodes.push(element("p", "at-chain__empty", empty));
    if (onAdd) {
      const addWrap = element("div", "at-chain__add");
      const btn = element("button", "at-button at-button--ghost at-button--sm at-button--full");
      btn.type = "button";
      btn.append(icon("plus"), addLabel || labels.add || "Add");
      btn.addEventListener("click", () => onAdd());
      addWrap.append(btn);
      if (onReorder) {
        addWrap.addEventListener("dragover", (event) => {
          if (dragged == null) return;
          event.preventDefault();
          addWrap.setAttribute("data-drop-over", "");
        });
        addWrap.addEventListener("dragleave", () => addWrap.removeAttribute("data-drop-over"));
        addWrap.addEventListener("drop", (event) => {
          event.preventDefault();
          addWrap.removeAttribute("data-drop-over");
          if (dragged == null) return;
          const delta = reorderDelta(indices, dragged, null);
          const from = dragged;
          dragged = null;
          if (delta != null) {
            onReorder(from, delta);
            root.dispatchEvent(new CustomEvent("atelier:chain-reorder", { bubbles: true, detail: { from, delta } }));
          }
        });
      }
      nodes.push(addWrap);
    }
    root.replaceChildren(...nodes);
  };
  render();
  return { update: render };
}

/// Reads the active theme's terminal palette (`--at-term-*` custom properties) as an object
/// compatible with xterm.js `ITheme` and other web terminal renderers.
export function terminalTheme(node = document.documentElement) {
  const style = getComputedStyle(node);
  const read = (name) => style.getPropertyValue(`--at-term-${name}`).trim();
  const names = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    "brightBlack", "brightRed", "brightGreen", "brightYellow", "brightBlue", "brightMagenta", "brightCyan", "brightWhite",
  ];
  const out = {
    background: read("bg"),
    foreground: read("fg"),
    cursor: read("cursor"),
    selectionBackground: read("selection"),
  };
  names.forEach((name, index) => {
    out[name] = read(`ansi-${index}`);
  });
  return out;
}

/// Smooth two-finger pinch zoom multiplier from consecutive finger spans, matching
/// `atelier::gestures::pinch_zoom_factor`.
export function pinchZoomFactor(previousSpan, currentSpan) {
  if (!Number.isFinite(previousSpan) || !Number.isFinite(currentSpan) || previousSpan <= 1 || currentSpan <= 1) return null;
  const ratio = currentSpan / previousSpan;
  return Number.isFinite(ratio) && ratio > 0 ? ratio : null;
}

/// Snaps `value` onto `anchor` within `tolerancePx` pixels capped at `maxUnits`, matching
/// `atelier::gestures::ruler_snap`.
export function rulerSnap(value, anchor, pixelsPerUnit, tolerancePx, maxUnits) {
  if (!Number.isFinite(pixelsPerUnit) || pixelsPerUnit <= 0 || maxUnits <= 0) return value;
  const limit = Math.min(Math.max(0, tolerancePx) / pixelsPerUnit, maxUnits);
  return Math.abs(value - anchor) <= limit ? anchor : value;
}

/// A compact status-bar pill for a live external connection (such as an MCP client), as
/// `LiveIndicator` is in gpui: `liveIndicator({ label, active, tone, activeTone, tooltip })`.
/// Returns the element with `element.update({ label, active, tooltip })`.
export function liveIndicator({ label = "", active = false, tone = "success", activeTone = "accent", tooltip } = {}) {
  const root = element("span", "at-live-indicator");
  root.dataset.tone = tone;
  root.dataset.activeTone = activeTone;
  const dot = element("span", "at-live-indicator__dot");
  const spinner = icon("spinner");
  spinner.classList.add("at-live-indicator__spinner", "at-spinner");
  const text = element("span", "at-live-indicator__label");
  root.append(dot, spinner, text);
  root.update = (next = {}) => {
    ({ label = label, active = active, tooltip = tooltip } = next);
    text.textContent = label;
    root.toggleAttribute("data-active", Boolean(active));
    if (tooltip) root.dataset.tooltip = tooltip;
    else delete root.dataset.tooltip;
  };
  root.update();
  return root;
}

/// Adaptive ruler label stride matching `atelier::timeline::label_every`.
export function labelEvery(majorWidth) {
  if (majorWidth >= 44) return 1;
  if (majorWidth >= 12) return 4;
  return 16;
}

/// Three-state arm latch helper matching `atelier::timeline::arm_latch`.
export function armLatch(armed, target) {
  if (armed) return "on";
  if (target) return "ready";
  return "off";
}

/// Built-in time formats matching `BarsBeats`, `Timecode`, and `Seconds` in `atelier::timeline`.
export const timeFormats = {
  barsBeats(beatsPerBar = 4) {
    const bpb = Math.max(1, Math.round(beatsPerBar));
    return {
      unitPerMajor: () => bpb,
      formatMajor: (unit) => String(Math.floor(Math.max(0, unit) / bpb) + 1),
      formatPosition: (unit) => {
        const beats = Math.max(0, unit);
        const bar = Math.floor(beats / bpb) + 1;
        const rem = beats - (bar - 1) * bpb;
        const beat = Math.floor(rem) + 1;
        const sub = Math.floor((rem - Math.floor(rem)) * 4) + 1;
        return `${bar}.${beat}.${sub}`;
      },
      majorLabelEvery: labelEvery,
    };
  },
  timecode(fps = 30) {
    const rate = Math.max(1, fps);
    return {
      unitPerMajor: () => 1,
      formatMajor: (unit) => {
        const total = Math.floor(Math.max(0, unit));
        const h = Math.floor(total / 3600);
        const m = Math.floor((total % 3600) / 60);
        const s = total % 60;
        const pad = (n) => String(n).padStart(2, "0");
        return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
      },
      formatPosition: (unit) => {
        const totalFrames = Math.floor(Math.max(0, unit) * rate);
        const fpsInt = Math.max(1, Math.round(rate));
        const frames = totalFrames % fpsInt;
        const totalSecs = Math.floor(totalFrames / fpsInt);
        const s = totalSecs % 60;
        const m = Math.floor(totalSecs / 60) % 60;
        const h = Math.floor(totalSecs / 3600);
        const pad = (n) => String(n).padStart(2, "0");
        return `${pad(h)}:${pad(m)}:${pad(s)}:${pad(frames)}`;
      },
      majorLabelEvery: (w) => (w >= 56 ? 1 : w >= 28 ? 2 : w >= 12 ? 5 : w >= 5 ? 15 : 60),
    };
  },
  seconds() {
    return {
      unitPerMajor: () => 1,
      formatMajor: (unit) => {
        const total = Math.round(Math.max(0, unit));
        if (total < 60) return `${total}s`;
        return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
      },
      formatPosition: (unit) => {
        const secs = Math.max(0, unit);
        const m = Math.floor(secs / 60);
        const rem = secs - m * 60;
        return m > 0 ? `${m}:${rem.toFixed(1).padStart(4, "0")}` : `${rem.toFixed(2)}s`;
      },
      majorLabelEvery: labelEvery,
    };
  },
};

/// Horizontal scroll/zoom geometry matching `atelier::timeline::TimeAxis`.
export function timeAxis({ pixelsPerUnit = 48, scrollUnits = 0, min = 6, max = 720 } = {}) {
  const state = {
    pixelsPerUnit: Math.min(max, Math.max(min, pixelsPerUnit)),
    scrollUnits: Math.max(0, scrollUnits),
    min,
    max,
  };
  return {
    get pixelsPerUnit() { return state.pixelsPerUnit; },
    get scrollUnits() { return state.scrollUnits; },
    set scrollUnits(v) { state.scrollUnits = Math.max(0, v); },
    unitToX: (unit) => (unit - state.scrollUnits) * state.pixelsPerUnit,
    xToUnit: (x) => state.scrollUnits + x / state.pixelsPerUnit,
    spanToWidth: (span) => span * state.pixelsPerUnit,
    widthToSpan: (width) => width / state.pixelsPerUnit,
    visibleRange: (width) => [state.scrollUnits, state.scrollUnits + width / state.pixelsPerUnit],
    zoomBy(factor, anchorX = 0) {
      const anchorUnit = state.scrollUnits + anchorX / state.pixelsPerUnit;
      state.pixelsPerUnit = Math.min(state.max, Math.max(state.min, state.pixelsPerUnit * factor));
      state.scrollUnits = Math.max(0, anchorUnit - anchorX / state.pixelsPerUnit);
    },
    zoomFraction: () => Math.min(1, Math.max(0, Math.log(state.pixelsPerUnit / state.min) / Math.log(state.max / state.min))),
    setZoomFraction(fraction) {
      const clamped = Math.min(1, Math.max(0, fraction));
      state.pixelsPerUnit = state.min * Math.exp(clamped * Math.log(state.max / state.min));
    },
    scrollBy(deltaX) {
      state.scrollUnits = Math.max(0, state.scrollUnits + deltaX / state.pixelsPerUnit);
    },
    majorTicks(format, width) {
      const majorUnits = Math.max(1e-6, format.unitPerMajor());
      const majorPx = majorUnits * state.pixelsPerUnit;
      if (majorPx <= 0 || width <= 0) return [];
      const stride = Math.max(1, (format.majorLabelEvery || labelEvery)(majorPx));
      const [start, end] = [state.scrollUnits, state.scrollUnits + width / state.pixelsPerUnit];
      const first = Math.floor(Math.max(0, start) / majorUnits);
      const last = Math.ceil(Math.max(0, end) / majorUnits);
      const out = [];
      for (let i = first; i <= last; i++) {
        const unit = i * majorUnits;
        out.push({ unit, x: (unit - state.scrollUnits) * state.pixelsPerUnit, label: i % stride === 0 ? format.formatMajor(unit) : null });
      }
      return out;
    },
  };
}

/// Interactive timeline ruler matching `atelier::timeline::TimelineRuler`.
export function timelineRuler(root, { axis, format = timeFormats.barsBeats(), playhead = null, loopRange = null, snapStep = null, onSeek } = {}) {
  root.classList.add("at-ruler");
  let state = { axis, format, playhead, loopRange, snapStep };
  const draw = () => {
    const width = root.clientWidth || 400;
    const nodes = [];
    if (state.loopRange && state.loopRange[1] > state.loopRange[0]) {
      const x0 = Math.max(0, state.axis.unitToX(state.loopRange[0]));
      const x1 = Math.min(width, state.axis.unitToX(state.loopRange[1]));
      if (x1 > x0) {
        const loop = element("div", "at-ruler__loop");
        loop.style.left = `${x0}px`;
        loop.style.width = `${x1 - x0}px`;
        nodes.push(loop);
      }
    }
    for (const tick of state.axis.majorTicks(state.format, width)) {
      const el = element("div", "at-ruler__tick");
      el.style.left = `${tick.x}px`;
      if (tick.label != null) {
        el.dataset.major = "";
        el.append(element("span", "at-ruler__label", tick.label));
      }
      nodes.push(el);
    }
    if (state.playhead != null) {
      const x = state.axis.unitToX(state.playhead);
      if (x >= -6 && x <= width + 6) {
        const head = element("div", "at-ruler__playhead");
        head.style.left = `${x}px`;
        nodes.push(head);
      }
    }
    root.replaceChildren(...nodes);
  };
  root.addEventListener("pointerdown", (event) => {
    if (!onSeek) return;
    const rect = root.getBoundingClientRect();
    let unit = Math.max(0, state.axis.xToUnit(event.clientX - rect.left));
    if (state.snapStep) {
      const nearest = Math.round(unit / state.snapStep) * state.snapStep;
      unit = Math.max(0, rulerSnap(unit, nearest, state.axis.pixelsPerUnit, 8, state.snapStep * 0.5));
    }
    onSeek(unit);
    root.dispatchEvent(new CustomEvent("atelier:timeline-seek", { bubbles: true, detail: { unit } }));
  });
  draw();
  return {
    update(next = {}) {
      state = { ...state, ...next };
      draw();
    },
  };
}

/// Track header row with colour stripe and three-state `Latch` buttons (`off` | `ready` | `on`).
export function trackHeader({ name, subtitle, stripe, selected = false, controls = [], onSelect } = {}) {
  const row = element("div", "at-track-header");
  row.setAttribute("aria-selected", String(Boolean(selected)));
  const bar = element("span", "at-track-header__stripe");
  if (stripe) bar.style.setProperty("--_stripe", stripe);
  const text = element("div", "at-track-header__text");
  text.append(element("span", "at-track-header__name", name));
  if (subtitle) text.append(element("span", "at-track-header__subtitle", subtitle));
  row.append(bar, text);
  if (controls.length) {
    const box = element("div", "at-track-header__controls");
    for (const ctrl of controls) {
      const btn = element("button", "at-latch", ctrl.label);
      btn.type = "button";
      btn.dataset.state = ctrl.state || "off";
      if (ctrl.tone) btn.dataset.tone = ctrl.tone;
      btn.addEventListener("click", (event) => {
        event.stopPropagation();
        ctrl.onClick?.(event);
      });
      box.append(btn);
    }
    row.append(box);
  }
  if (onSelect) row.addEventListener("click", () => onSelect());
  return row;
}

/// Proportional narrow-viewport side-dock width clamping matching
/// `atelier::workspace::DockConstraints::side_widths`.
export function sideWidths([askedLeft, askedRight], viewport, keep) {
  const total = askedLeft + askedRight;
  const room = Math.max(0, viewport - keep);
  if (total <= room || total <= 0) return [askedLeft, askedRight];
  const left = Math.floor((room * askedLeft) / total);
  return [left, room - left];
}

/// Bottom-dock height clamping matching `atelier::workspace::DockConstraints::bottom_height`.
export function bottomHeight(asked, viewport, chrome, minCenter = 140) {
  return Math.min(asked, Math.max(0, viewport - chrome - minCenter));
}

/// Compact row of icon switches for toggling docked workspace panels, matching
/// `atelier::workspace::DockSwitches`.
export function dockSwitches(root, { switches = [], onToggle } = {}) {
  root.classList.add("at-dock-switches");
  let items = switches;
  const draw = () => {
    const nodes = items.map((sw) => {
      const btn = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      btn.type = "button";
      btn.setAttribute("aria-pressed", String(Boolean(sw.active)));
      btn.disabled = Boolean(sw.disabled);
      if (sw.tooltip) btn.dataset.tooltip = sw.tooltip;
      if (sw.shortcut) btn.dataset.shortcut = sw.shortcut;
      btn.append(icon(sw.icon));
      btn.addEventListener("click", () => {
        sw.onClick?.();
        onToggle?.(sw.id);
        root.dispatchEvent(new CustomEvent("atelier:dock-toggle", { bubbles: true, detail: { id: sw.id } }));
      });
      return btn;
    });
    root.replaceChildren(...nodes);
  };
  draw();
  return {
    update(next) {
      items = next;
      draw();
    },
  };
}

/// Multi-document tab strip with horizontal scrolling, dirty dot (`•`), per-tab close button, and
/// trailing `+` button, matching `atelier::workspace::ProjectTabBar`.
export function projectTabBar(root, { tabs = [], hideWhenSingle = true, onSelect, onClose, onNew, labels = {} } = {}) {
  root.classList.add("at-project-tabs");
  let state = { tabs, hideWhenSingle };
  const draw = () => {
    const visible = !state.hideWhenSingle || state.tabs.length > 1;
    root.hidden = !visible;
    if (!visible) {
      root.replaceChildren();
      return;
    }
    const list = element("div", "at-project-tabs__list");
    list.setAttribute("role", "tablist");
    for (const tab of state.tabs) {
      const item = element("div", "at-project-tab");
      item.setAttribute("role", "tab");
      item.setAttribute("aria-selected", String(Boolean(tab.active)));
      const select = element("button", "at-project-tab__select", tab.dirty ? `${tab.title} •` : tab.title);
      select.type = "button";
      if (tab.tooltip) select.dataset.tooltip = tab.tooltip;
      select.addEventListener("click", () => {
        onSelect?.(tab.id);
        root.dispatchEvent(new CustomEvent("atelier:tab-select", { bubbles: true, detail: { id: tab.id } }));
      });
      item.append(select);
      if (onClose) {
        const close = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
        close.type = "button";
        close.dataset.tooltip = labels.closeTab || "Close tab";
        close.append(icon("close", { size: 12 }));
        close.addEventListener("click", (event) => {
          event.stopPropagation();
          onClose(tab.id);
          root.dispatchEvent(new CustomEvent("atelier:tab-close", { bubbles: true, detail: { id: tab.id } }));
        });
        item.append(close);
      }
      list.append(item);
    }
    const children = [list];
    if (onNew) {
      const add = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      add.type = "button";
      add.dataset.tooltip = labels.newTab || "New project";
      add.append(icon("plus", { size: 13 }));
      add.addEventListener("click", () => {
        onNew();
        root.dispatchEvent(new CustomEvent("atelier:tab-new", { bubbles: true }));
      });
      children.push(add);
    }
    root.replaceChildren(...children);
  };
  draw();
  return {
    update(next = {}) {
      state = { ...state, ...next };
      draw();
    },
  };
}

const DOCK_DEFAULTS = {
  minSide: 180,
  maxSide: 520,
  minBottom: 120,
  maxBottom: 720,
  defaultLeft: 240,
  defaultBottom: 260,
  defaultRight: 280,
};

/// Computes a dock's clamped size after dragging its divider by `delta`, matching
/// `atelier::workspace::DockConstraints::resized`.
export function resizedDock(dock, startSize, delta, available, constraints = DOCK_DEFAULTS) {
  const c = { ...DOCK_DEFAULTS, ...constraints };
  const isSide = dock !== "bottom";
  const wanted = dock === "left" ? startSize + delta : startSize - delta;
  const floor = isSide ? c.minSide : c.minBottom;
  const ceiling = isSide ? Math.min(c.maxSide, available) : available;
  return Math.max(floor, Math.min(Math.max(floor, ceiling), wanted));
}

/// Resolves which dock edge (or `"detach"` when dragged outside) `pointer` hits relative to
/// `bounds`, matching `atelier::workspace::dock_drop_target`.
export function dockDropTarget(pointer, bounds, { edgeRatio = 0.22, minEdge = 72, maxEdge = 220, detachMargin = 24 } = {}) {
  if (bounds.width <= 0 || bounds.height <= 0) return null;
  const { x, y } = pointer;
  const right = bounds.x + bounds.width;
  const bottom = bounds.y + bounds.height;
  if (
    x < bounds.x - detachMargin ||
    x > right + detachMargin ||
    y < bounds.y - detachMargin ||
    y > bottom + detachMargin
  ) {
    return "detach";
  }
  if (x < bounds.x || x > right || y < bounds.y || y > bottom) return null;

  const sideBand = Math.max(minEdge, Math.min(maxEdge, bounds.width * edgeRatio));
  const bottomBand = Math.max(minEdge, Math.min(maxEdge, bounds.height * edgeRatio));
  const distLeft = x - bounds.x;
  const distRight = right - x;
  const distBottom = bottom - y;

  if (distLeft <= sideBand && distLeft <= distRight && distLeft <= distBottom) return "left";
  if (distRight <= sideBand && distRight <= distBottom) return "right";
  if (distBottom <= bottomBand) return "bottom";
  return null;
}

/// Visual drop-target overlay matching `atelier::workspace::DockDropOverlay`.
export function dockDropOverlay(root, { target = null, previewSize = null, detachLabel = "Release to open in separate window" } = {}) {
  root.classList.add("at-dock-drop-overlay");
  let state = { target, previewSize, detachLabel };
  const draw = () => {
    if (!state.target) {
      root.hidden = true;
      root.replaceChildren();
      return;
    }
    root.hidden = false;
    if (state.target === "detach") {
      const wrap = element("div", "at-dock-drop-overlay__detach");
      const card = element("div", "at-dock-drop-overlay__detach-card");
      card.append(icon("external-link", { size: 16 }), document.createTextNode(state.detachLabel));
      wrap.append(card);
      root.replaceChildren(wrap);
      return;
    }
    const zone = element("div", "at-dock-drop-overlay__zone");
    zone.dataset.target = state.target;
    if (state.previewSize != null) {
      zone.style.setProperty("--_preview-size", `${state.previewSize}px`);
    }
    root.replaceChildren(zone);
  };
  draw();
  return {
    update(next = {}) {
      state = { ...state, ...next };
      draw();
    },
  };
}

/// Draggable and keyboard-accessible dock resize handle matching
/// `atelier::workspace::DockSplitter`.
export function dockSplitter(
  el,
  { dock = "left", size = 240, available = 600, constraints = DOCK_DEFAULTS, step = 16, onResize, onReset } = {},
) {
  let state = { dock, size, available, constraints, step };
  const syncClass = () => {
    const vertical = state.dock !== "bottom";
    el.className = `at-dock-splitter ${vertical ? "at-dock-splitter--vertical" : "at-dock-splitter--horizontal"}`;
    el.setAttribute("role", "separator");
    el.setAttribute("aria-orientation", vertical ? "vertical" : "horizontal");
    el.tabIndex = 0;
  };
  syncClass();

  el.addEventListener("dblclick", () => {
    onReset?.();
    el.dispatchEvent(new CustomEvent("atelier:dock-reset", { bubbles: true, detail: { dock: state.dock } }));
  });

  el.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const startCoord = state.dock === "bottom" ? event.clientY : event.clientX;
    const startSize = state.size;
    el.dataset.dragging = "true";
    el.setPointerCapture?.(event.pointerId);

    const onMove = (moveEvent) => {
      const coord = state.dock === "bottom" ? moveEvent.clientY : moveEvent.clientX;
      const next = resizedDock(state.dock, startSize, coord - startCoord, state.available, state.constraints);
      state.size = next;
      onResize?.(next);
      el.dispatchEvent(new CustomEvent("atelier:dock-resize", { bubbles: true, detail: { dock: state.dock, size: next } }));
    };
    const onUp = () => {
      delete el.dataset.dragging;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
  });

  el.addEventListener("keydown", (event) => {
    const isSide = state.dock !== "bottom";
    let delta = null;
    if (isSide && event.key === "ArrowLeft") delta = -state.step;
    else if (isSide && event.key === "ArrowRight") delta = state.step;
    else if (!isSide && event.key === "ArrowUp") delta = -state.step;
    else if (!isSide && event.key === "ArrowDown") delta = state.step;
    else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onReset?.();
      return;
    }
    if (delta != null) {
      event.preventDefault();
      const next = resizedDock(state.dock, state.size, delta, state.available, state.constraints);
      state.size = next;
      onResize?.(next);
    }
  });

  return {
    update(next = {}) {
      state = { ...state, ...next };
      syncClass();
    },
  };
}

/// Standard dockable workspace panel matching `atelier::workspace::DockPanel`.
/// When `presentation` is `"detached"`, the panel header and outer border are omitted so the body
/// renders flush inside a `detachedWindowFrame` without a double frame.
export function dockPanel(
  root,
  {
    title = "",
    presentation = "right",
    iconName = null,
    surface = false,
    bordered = true,
    allowedDocks = ["left", "bottom", "right"],
    onMoveDock = null,
    onDetach = null,
    onClose = null,
    content = null,
    labels = {},
  } = {},
) {
  let state = { title, presentation, iconName, surface, bordered, allowedDocks, content };
  const draw = () => {
    const detached = state.presentation === "detached";
    root.className = "at-dock-panel";
    if (detached) {
      root.classList.add("at-dock-panel--detached");
    } else {
      root.classList.add("at-chrome", `at-dock-panel--${state.presentation}`);
      if (state.surface) root.classList.add("at-dock-panel--surface");
      if (!state.bordered) root.classList.add("at-dock-panel--borderless");
    }

    const body = element("div", "at-dock-panel__body");
    if (state.content) body.append(state.content);

    if (detached) {
      root.replaceChildren(body);
      return;
    }

    const header = element("div", "at-dock-panel__header");
    const titleWrap = element("div", "at-dock-panel__title");
    if (state.iconName) titleWrap.append(icon(state.iconName, { size: 14 }));
    titleWrap.append(element("span", "at-dock-panel__title-text", state.title));
    header.append(titleWrap);

    const actions = element("div", "at-dock-panel__actions");
    if (onMoveDock) {
      const dockIcons = { left: "sidebar-left", bottom: "chevron-down", right: "sidebar-right" };
      const dockLabels = {
        left: labels.dockLeft || "Dock left",
        bottom: labels.dockBottom || "Dock bottom",
        right: labels.dockRight || "Dock right",
      };
      for (const target of state.allowedDocks) {
        if (target === state.presentation) continue;
        const btn = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
        btn.type = "button";
        btn.dataset.tooltip = dockLabels[target];
        btn.append(icon(dockIcons[target], { size: 14 }));
        btn.addEventListener("click", () => onMoveDock(target));
        actions.append(btn);
      }
    }
    if (onDetach) {
      const btn = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      btn.type = "button";
      btn.dataset.tooltip = labels.detach || "Open in separate window";
      btn.append(icon("external-link", { size: 14 }));
      btn.addEventListener("click", () => onDetach());
      actions.append(btn);
    }
    if (onClose) {
      const btn = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      btn.type = "button";
      btn.dataset.tooltip = labels.close || "Close panel";
      btn.append(icon("close", { size: 14 }));
      btn.addEventListener("click", () => onClose());
      actions.append(btn);
    }
    if (actions.childElementCount > 0) header.append(actions);
    root.replaceChildren(header, body);
  };
  draw();
  return {
    update(next = {}) {
      state = { ...state, ...next };
      draw();
    },
  };
}

/// Detached panel window root matching `atelier::workspace::DetachedWindowFrame`: combines a
/// title bar (with trailing re-attach button) and a flush zero-padding body.
export function detachedWindowFrame(
  root,
  { title = "", onReattach = null, content = null, labels = {} } = {},
) {
  root.classList.add("at-detached-window");
  let state = { title, content };
  const draw = () => {
    const bar = element("header", "at-title-bar at-chrome");
    const leading = element("div", "at-title-bar__side");
    const heading = element("div", "at-title-bar__title", state.title);
    const trailing = element("div", "at-title-bar__side at-title-bar__side--end");
    if (onReattach) {
      const btn = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
      btn.type = "button";
      btn.dataset.tooltip = labels.reattach || "Dock back into window";
      btn.append(icon("window-restore", { size: 14 }));
      btn.addEventListener("click", () => onReattach());
      trailing.append(btn);
    }
    bar.append(leading, heading, trailing);

    const body = element("div", "at-detached-window__body");
    if (state.content) body.append(state.content);
    root.replaceChildren(bar, body);
  };
  draw();
  return {
    update(next = {}) {
      state = { ...state, ...next };
      draw();
    },
  };
}

/// Scores how well a multi-word `query` matches `text` as a case-insensitive subsequence,
/// matching `atelier::palette::match_score`.
export function matchScore(query, text) {
  const words = String(query || "").trim().split(/\s+/).filter(Boolean);
  if (!words.length) return 0;
  const hay = [...String(text || "").toLowerCase()];
  let total = 0;
  for (const word of words) {
    const needle = [...word.toLowerCase()];
    let score = 0;
    let prev = -1;
    let from = 0;
    for (const ch of needle) {
      const idx = hay.indexOf(ch, from);
      if (idx === -1) return null;
      score += 1;
      if (idx === 0) score += 6;
      if (idx === 0 || /[\s/\-_:·(\[「（]/.test(hay[idx - 1])) score += 8;
      if (prev !== -1 && idx === prev + 1) score += 5;
      prev = idx;
      from = idx + 1;
    }
    score -= Math.floor(hay.length / 4);
    total += score;
  }
  return total;
}

/// Bilingual score matching `atelier::palette::best_score`.
export function bestScore(query, drawn, alias = null) {
  const a = matchScore(query, drawn);
  const b = alias ? matchScore(query, alias) : null;
  if (a !== null && b !== null) return Math.max(a, b);
  return a ?? b;
}

/// Filters palette entries by descending score, preserving original order on ties.
export function filterPaletteEntries(entries, query) {
  const q = String(query || "").trim();
  if (!q) return entries.map((_, i) => i);
  const scored = [];
  entries.forEach((entry, index) => {
    const haystack = entry.group ? `${entry.group} ${entry.label}` : entry.label;
    const score = bestScore(q, haystack, entry.alias || null);
    if (score !== null) scored.push([index, score]);
  });
  scored.sort((a, b) => b[1] - a[1] || a[0] - b[0]);
  return scored.map(([index]) => index);
}

/// Opens a modal command palette matching `atelier::CommandPalette`.
export function openCommandPalette({
  entries = [],
  placeholder = "Type a command…",
  hint = "↑↓ navigate · Enter run · Esc close",
  emptyMessage = (q) => `No commands match “${q}”`,
  visibleRows = 9,
  onRun = null,
} = {}) {
  const previousFocus = document.activeElement;
  const backdrop = element("div", "at-palette-backdrop");
  const sheet = element("div", "at-palette");
  sheet.setAttribute("role", "dialog");
  sheet.setAttribute("aria-modal", "true");

  const searchBar = element("div", "at-palette__search");
  const input = element("input", "at-palette__input");
  input.type = "text";
  input.placeholder = placeholder;
  searchBar.append(icon("search", { size: 15 }), input);

  const list = element("div", "at-palette__list");
  const footer = element("div", "at-palette__footer");
  const hintEl = element("span", "", hint);
  const countEl = element("span", "");
  footer.append(hintEl, countEl);

  sheet.append(searchBar, list, footer);
  backdrop.append(sheet);
  document.body.append(backdrop);

  let selected = 0;
  let matches = filterPaletteEntries(entries, "");

  const close = () => {
    backdrop.remove();
    if (previousFocus instanceof HTMLElement) previousFocus.focus();
  };

  const runSelected = () => {
    const idx = matches[selected];
    const entry = idx != null ? entries[idx] : null;
    if (!entry || entry.disabled) return;
    close();
    entry.onSelect?.();
    onRun?.(entry.command ?? entry);
  };

  const draw = () => {
    matches = filterPaletteEntries(entries, input.value);
    if (selected >= matches.length) selected = Math.max(0, matches.length - 1);
    countEl.textContent = `${matches.length} / ${entries.length}`;
    list.replaceChildren();
    if (!matches.length) {
      list.append(element("div", "at-palette__empty", emptyMessage(input.value)));
      return;
    }
    const half = Math.floor(visibleRows / 2);
    const start = Math.min(Math.max(0, selected - half), Math.max(0, matches.length - visibleRows));
    const slice = matches.slice(start, start + visibleRows);
    slice.forEach((entryIdx, offset) => {
      const pos = start + offset;
      const entry = entries[entryIdx];
      const row = element(
        "button",
        `at-palette__row${pos === selected ? " at-palette__row--selected" : ""}${entry.disabled ? " at-palette__row--disabled" : ""}`,
      );
      row.type = "button";
      row.disabled = Boolean(entry.disabled);
      const text = element("span", "at-palette__row-text");
      if (entry.group) text.append(element("span", "at-palette__group", entry.group));
      text.append(element("span", "at-palette__label", entry.label));
      row.append(text);
      if (entry.shortcut) row.append(element("kbd", "at-kbd", entry.shortcut));
      row.addEventListener("mouseenter", () => {
        selected = pos;
        draw();
      });
      row.addEventListener("click", () => {
        selected = pos;
        runSelected();
      });
      list.append(row);
    });
  };

  input.addEventListener("input", () => {
    selected = 0;
    draw();
  });
  input.addEventListener("keydown", (event) => {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      if (matches.length) selected = (selected + 1) % matches.length;
      draw();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (matches.length) selected = (selected - 1 + matches.length) % matches.length;
      draw();
    } else if (event.key === "Enter") {
      event.preventDefault();
      runSelected();
    }
  });
  backdrop.addEventListener("mousedown", (event) => {
    if (event.target === backdrop) close();
  });

  draw();
  input.focus();
  return { close };
}

/// How many pinned title-bar menu categories fit in `windowWidth`, matching
/// `atelier::app_menu::visible_pinned_count`.
export function visiblePinnedCount(windowWidth, pinnedTotal) {
  const maxVisible = windowWidth >= 900 ? pinnedTotal : windowWidth >= 760 ? 2 : windowWidth >= 640 ? 1 : 0;
  return Math.min(pinnedTotal, maxVisible);
}

/// Mounts a responsive application menu bar (hamburger two-pane menu + width-responsive pinned
/// title-bar dropdowns) matching `atelier::AppMenuHost`.
export function appMenuBar(root, { sections = [], onRun = null, menuLabel = "Menu" } = {}) {
  root.classList.add("at-app-menu-bar");
  let openState = null;
  let overlay = null;

  const close = () => {
    openState = null;
    overlay?.remove();
    overlay = null;
    drawTriggers();
  };

  const renderOverlay = (anchorRect) => {
    overlay?.remove();
    if (!openState || !sections.length) return;
    const panel = element("div", "at-app-menu");
    panel.style.left = `${Math.max(8, Math.min(anchorRect.left, window.innerWidth - 260))}px`;
    panel.style.top = `${anchorRect.bottom + 4}px`;

    if (!openState.fromTitlebar) {
      const rail = element("div", "at-app-menu__rail");
      sections.forEach((sec, idx) => {
        const btn = element("button", `at-app-menu__cat${idx === openState.section ? " at-app-menu__cat--active" : ""}`);
        btn.type = "button";
        btn.append(element("span", "", sec.label), icon("chevron-right", { size: 12 }));
        btn.addEventListener("mouseenter", () => {
          if (openState.section !== idx) {
            openState.section = idx;
            renderOverlay(anchorRect);
          }
        });
        btn.addEventListener("click", () => {
          openState.section = idx;
          renderOverlay(anchorRect);
        });
        rail.append(btn);
      });
      panel.append(rail);
    }

    const col = element("div", "at-app-menu__commands");
    const active = sections[openState.section] || sections[0];
    for (const row of active.items || []) {
      if (row === "separator") {
        col.append(element("div", "at-menu-sep"));
      } else if (row.heading) {
        col.append(element("div", "at-caption", row.heading));
      } else {
        const item = element("button", `at-menu-item${row.danger ? " at-menu-item--danger" : ""}`);
        item.type = "button";
        item.disabled = Boolean(row.disabled);
        const check = element("span", "at-menu-item__check");
        if (row.checked) check.append(icon("check", { size: 12 }));
        item.append(check, element("span", "at-menu-item__label", row.label));
        if (row.shortcut) item.append(element("span", "at-menu-item__shortcut", row.shortcut));
        item.addEventListener("click", () => {
          close();
          row.onSelect?.();
          onRun?.(row.command ?? row);
        });
        col.append(item);
      }
    }
    panel.append(col);
    document.body.append(panel);
    overlay = panel;
  };

  const hamburger = element("button", "at-button at-button--ghost at-button--sm at-button--icon");
  hamburger.type = "button";
  hamburger.dataset.tooltip = menuLabel;
  hamburger.append(icon("menu", { size: 15 }));
  hamburger.addEventListener("click", () => {
    if (openState && !openState.fromTitlebar) {
      close();
    } else {
      openState = { fromTitlebar: false, section: 0 };
      drawTriggers();
      renderOverlay(hamburger.getBoundingClientRect());
    }
  });

  const drawTriggers = () => {
    hamburger.classList.toggle("is-selected", Boolean(openState && !openState.fromTitlebar));
    const pinned = sections.map((s, i) => (s.pinned ? i : -1)).filter((i) => i >= 0);
    const visible = pinned.slice(0, visiblePinnedCount(window.innerWidth, pinned.length));
    const nodes = [hamburger];
    for (const idx of visible) {
      const btn = element("button", "at-button at-button--ghost at-button--sm", sections[idx].label);
      btn.type = "button";
      btn.classList.toggle("is-selected", Boolean(openState && openState.fromTitlebar && openState.section === idx));
      btn.addEventListener("click", () => {
        if (openState && openState.fromTitlebar && openState.section === idx) {
          close();
        } else {
          openState = { fromTitlebar: true, section: idx };
          drawTriggers();
          renderOverlay(btn.getBoundingClientRect());
        }
      });
      btn.addEventListener("mouseenter", () => {
        if (openState && openState.fromTitlebar && openState.section !== idx) {
          openState.section = idx;
          drawTriggers();
          renderOverlay(btn.getBoundingClientRect());
        }
      });
      nodes.push(btn);
    }
    root.replaceChildren(...nodes);
  };

  document.addEventListener("mousedown", (event) => {
    if (openState && !root.contains(event.target) && !overlay?.contains(event.target)) close();
  });
  document.addEventListener("keydown", (event) => {
    if (openState && event.key === "Escape") close();
  });
  window.addEventListener("resize", drawTriggers);
  drawTriggers();
  return { close, refresh: drawTriggers };
}

/// Mounts a single-selection dropdown with keyboard navigation and 900 ms resetting type-ahead
/// search, matching `atelier::Select`.
export function selectDropdown(
  root,
  { options = [], selected = null, placeholder = "Select…", fullWidth = false, onChange = null } = {},
) {
  root.classList.add("at-select");
  if (fullWidth) root.classList.add("at-select--full");
  let value = selected;
  let open = false;
  let highlighted = -1;
  let popup = null;
  let typeahead = "";
  let lastTyped = 0;

  const trigger = element("button", `at-button${fullWidth ? " at-button--full" : ""}`);
  trigger.type = "button";
  trigger.setAttribute("aria-haspopup", "listbox");

  const close = (restoreFocus = false) => {
    open = false;
    popup?.remove();
    popup = null;
    drawTrigger();
    if (restoreFocus) trigger.focus();
  };

  const drawTrigger = () => {
    const current = options.find((o) => o.value === value);
    trigger.replaceChildren(
      element("span", "", current ? current.label : placeholder),
      icon(open ? "chevron-up" : "chevron-down", { size: 13 }),
    );
    trigger.setAttribute("aria-expanded", String(open));
  };

  const drawPopup = () => {
    popup?.remove();
    if (!open) return;
    const rect = trigger.getBoundingClientRect();
    const list = element("div", "at-select__popup");
    list.setAttribute("role", "listbox");
    list.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - Math.max(rect.width, 180) - 8))}px`;
    const estHeight = Math.min(280, options.length * 42 + 12);
    const fitsBelow = rect.bottom + 4 + estHeight <= window.innerHeight - 8;
    list.style.top = fitsBelow
      ? `${rect.bottom + 4}px`
      : `${Math.max(8, rect.top - estHeight - 4)}px`;
    list.style.minWidth = `${Math.max(rect.width, 180)}px`;

    options.forEach((opt, idx) => {
      const isSelected = opt.value === value;
      const isHighlighted = idx === highlighted;
      const row = element(
        "button",
        `at-select__option${isSelected ? " at-select__option--selected" : ""}${isHighlighted ? " at-select__option--highlighted" : ""}`,
      );
      row.type = "button";
      row.disabled = Boolean(opt.disabled);
      const check = element("span", "at-menu-item__check");
      if (isSelected) check.append(icon("check", { size: 12 }));
      const text = element("span", "at-select__option-text");
      text.append(element("span", "", opt.label));
      if (opt.detail) text.append(element("span", "at-select__option-detail", opt.detail));
      row.append(check, text);
      row.addEventListener("click", () => {
        value = opt.value;
        close(true);
        onChange?.(value);
      });
      list.append(row);
    });
    document.body.append(list);
    popup = list;
  };

  trigger.addEventListener("click", () => {
    if (open) {
      close(true);
    } else {
      open = true;
      highlighted = options.findIndex((o) => o.value === value);
      typeahead = "";
      drawTrigger();
      drawPopup();
    }
  });

  document.addEventListener("keydown", (event) => {
    if (!open) return;
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault();
      close(true);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const enabled = options.map((o, i) => (!o.disabled ? i : -1)).filter((i) => i >= 0);
      if (!enabled.length) return;
      const curPos = enabled.indexOf(highlighted);
      const delta = event.key === "ArrowDown" ? 1 : -1;
      highlighted = enabled[((curPos < 0 ? (delta > 0 ? -1 : 0) : curPos) + delta + enabled.length) % enabled.length];
      drawPopup();
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      const opt = options[highlighted];
      if (opt && !opt.disabled) {
        value = opt.value;
        close(true);
        onChange?.(value);
      }
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const now = Date.now();
      const expired = now - lastTyped > 900;
      const cycle = !expired && typeahead.toLowerCase() === event.key.toLowerCase();
      if (expired) typeahead = "";
      if (!cycle) typeahead += event.key;
      lastTyped = now;
      const q = typeahead.toLowerCase();
      const start = cycle && highlighted >= 0 ? (highlighted + 1) % options.length : 0;
      for (let off = 0; off < options.length; off++) {
        const idx = (start + off) % options.length;
        if (!options[idx].disabled && options[idx].label.toLowerCase().startsWith(q)) {
          highlighted = idx;
          drawPopup();
          break;
        }
      }
    }
  });

  document.addEventListener("mousedown", (event) => {
    if (open && !root.contains(event.target) && !popup?.contains(event.target)) close(false);
  });

  root.replaceChildren(trigger);
  drawTrigger();
  return {
    setValue(next) {
      value = next;
      drawTrigger();
    },
    close,
  };
}

/// Mounts a wrapping choice chip group matching `atelier::ChoiceGroup`.
export function choiceGroup(root, { options = [], selected = null, onChange = null } = {}) {
  root.classList.add("at-choice-group");
  let value = selected;
  const draw = () => {
    const nodes = options.map((opt) => {
      const btn = element("button", "at-button at-button--sm", opt.label);
      btn.type = "button";
      btn.disabled = Boolean(opt.disabled);
      btn.classList.toggle("is-selected", opt.value === value);
      if (opt.tooltip) btn.dataset.tooltip = opt.tooltip;
      btn.addEventListener("click", () => {
        value = opt.value;
        draw();
        onChange?.(value);
      });
      return btn;
    });
    root.replaceChildren(...nodes);
  };
  draw();
  return {
    setValue(next) {
      value = next;
      draw();
    },
  };
}
