// The parts taken from Auris Studio in December 2026, as the gpui example `studio_parts` shows
// them: one card each, added to the showcase's component gallery.
import { addableGroup, appMenuBar, armLatch, banner, choiceGroup, chromaWheel, contextMenu, detachedWindowFrame, dockDropOverlay, dockPanel, dockSplitter, dockSwitches, modeChip, openCommandPalette, openDialog, dropZone, hydrate, pathField, projectTabBar, rating, runCost, selectDropdown, serviceRow, spectrogram, timeAxis, timeFormats, timelineRuler, trackHeader, wheelIntent, zoomFactor, zoomSlider, updateNotice, versionList } from "./atelier/atelier.js";

const gallery = document.querySelector('[data-view="components"] .gallery');

function card(title, build) {
  const section = document.createElement("div");
  section.className = "at-card at-card--padded";
  section.innerHTML = `<div class="at-section-header"><h3 class="at-heading"></h3></div>`;
  section.querySelector("h3").textContent = title;
  build(section);
  gallery.append(section);
  hydrate(section);
  return section;
}

// ContextMenu: right-click the clip, or press the button.
card("Context menu", (section) => {
  const state = { loop: true, mute: false, color: "coral" };
  const said = document.createElement("p");
  said.className = "at-muted";
  said.textContent = "Right-click the clip, or press the button.";
  const open = (x, y) =>
    contextMenu({
      x,
      y,
      title: "Verse 2",
      items: [
        { label: "Rename", shortcut: "F2", onSelect: () => (said.textContent = "Renamed") },
        { label: "Duplicate", shortcut: "Ctrl+D", onSelect: () => (said.textContent = "Duplicated") },
        "separator",
        { heading: "Playback" },
        { label: "Loop", checked: state.loop, onSelect: () => (state.loop = !state.loop) },
        { label: "Mute", checked: state.mute, onSelect: () => (state.mute = !state.mute) },
        { label: "Freeze", disabled: true },
        "separator",
        { heading: "Colour" },
        { label: "Coral", swatch: "#e06b50", checked: state.color === "coral", onSelect: () => { state.color = "coral"; said.textContent = "Colour: Coral"; } },
        { label: "Sky", swatch: "#4b93ff", checked: state.color === "sky", onSelect: () => { state.color = "sky"; said.textContent = "Colour: Sky"; } },
        "separator",
        { label: "Delete", icon: "trash", danger: true, onSelect: () => (said.textContent = "Deleted") },
      ],
    });
  const row = document.createElement("div");
  row.className = "row";
  const clip = document.createElement("div");
  clip.className = "studio-clip";
  clip.textContent = "Verse 2 · right-click";
  clip.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    open(event.clientX, event.clientY);
  });
  const add = document.createElement("button");
  add.className = "at-button";
  add.innerHTML = `<span data-icon="plus"></span>Add a technique`;
  add.addEventListener("click", () => {
    const box = add.getBoundingClientRect();
    open(box.left, box.bottom + 4);
  });
  row.append(clip, add);
  section.append(row, said);
  if (new URLSearchParams(location.search).has("menu")) {
    requestAnimationFrame(() => {
      const box = clip.getBoundingClientRect();
      open(box.left + 40, box.top + 30);
    });
  }
});

// Scrollbar: a panel taller than its box.
card("Scrollbar", (section) => {
  const list = document.createElement("div");
  list.className = "at-scroll studio-scroll";
  for (let index = 1; index <= 40; index++) {
    const row = document.createElement("div");
    row.className = "at-list-item";
    row.textContent = `Take ${index}`;
    list.append(row);
  }
  section.append(list);
});

// VersionList: undone edits, then versions; the chosen one shows what changed since.
card("Version history", (section) => {
  const frame = document.createElement("div");
  frame.className = "studio-history";
  const root = document.createElement("div");
  section.append(frame);
  let hearing = "v3";
  let strip = null;
  const showHearing = () => {
    strip?.remove();
    strip = null;
    if (!hearing) return;
    const name = versions.find(([id]) => id === hearing)[1];
    strip = banner({
      message: `Playing \u201c${name}\u201d in place of the song`,
      tone: "accent",
      icon: "headphones",
      actions: [{ label: "Back to the song", onClick: () => { hearing = null; showHearing(); list.update({ sections: sections() }); } }],
    });
    frame.prepend(strip);
  };
  const versions = [
    ["v4", "Before the agent's request", "4 min ago", "Agent · 6 tracks, 418 notes", null, ["Strings: 2 clips added in bars 17–24", "Drums: 36 notes moved"]],
    ["v3", "Chorus lift", "1 h ago", "You · 6 tracks, 377 notes", "the one with the key change", ["Bass: new clip, bars 9–16", "Tempo 118 → 120 BPM", "Vocal: lyrics in bars 9–12"]],
    ["v2", "Saved", "Yesterday 18:04", "You · 5 tracks, 290 notes", null, ["Strings: new track"]],
  ];
  const sections = () => [
    { title: "Undone edits", rows: [{ id: "u1", title: "3 edits: move notes", trailing: [{ label: "Restore", value: "restore" }] }] },
    {
      title: "Versions",
      rows: versions.map(([id, title, when, detail, note, changes]) => ({
        id, title, when, detail, note, changes, changesTitle: "Changes since",
        actions: [{ label: "Restore", value: "restore" }, { label: "Listen", value: "listen", icon: "headphones", pressed: hearing === id }],
      })),
    },
  ];
  frame.append(root);
  const list = versionList(root, { sections: sections(), selected: "v3", empty: "No versions yet." });
  showHearing();
  root.addEventListener("atelier:version-action", (event) => {
    if (event.detail.value === "listen") hearing = hearing === event.detail.id ? null : event.detail.id;
    list.update({ sections: sections() });
    showHearing();
  });
});

// Banner: states the person should keep in mind, and the way out of them.
card("Banners", (section) => {
  const frame = document.createElement("div");
  frame.className = "studio-history";
  frame.append(
    banner({ message: "2 parts have no sound: the SoundFont Strings.sf2 is missing.", tone: "warning", actions: [{ label: "Find it…" }], dismissible: true }),
    banner({ message: "Opened read-only: another window is editing this song." }),
  );
  section.append(frame);
});

// DropZone: drop audio files on the pads, or on the empty box to start a kit.
card("Dropping files", (section) => {
  const said = document.createElement("p");
  said.className = "at-muted";
  said.textContent = "Drag audio files from the desktop onto the pads.";
  const pads = document.createElement("div");
  const empty = document.createElement("div");
  const addPad = (name) => {
    const row = document.createElement("div");
    row.className = "at-list-item";
    row.innerHTML = `<span data-icon="waveform"></span>`;
    row.append(name);
    pads.append(row);
    hydrate(row);
  };
  ["Kick.wav", "Snare.wav", "Hat closed.wav"].forEach(addPad);
  const onDrop = ({ accepted, rejected }) => {
    accepted.forEach((file) => addPad(file.name));
    said.textContent = rejected.length ? `Added ${accepted.length}; ${rejected.length} not audio.` : `Added ${accepted.length} pads.`;
  };
  dropZone(pads, { accepts: ["wav", "flac", "aiff"], onDrop });
  dropZone(empty, { accepts: ["wav", "flac", "aiff"], hint: "Drop audio files to start a kit", onDrop });
  section.append(pads, said, empty);
});

// ServiceRow, PathField, UpdateNotice: the programs the app runs or talks to, as in Settings.
card("Outside programs", (section) => {
  const frame = document.createElement("div");
  frame.className = "studio-history";
  frame.style.padding = "0 var(--at-space-md)";
  let running = true;
  const path = pathField({
    path: "/opt/voicevox_engine/linux-cpu/run",
    onChoose: () => path.setPath("/home/me/voicevox/run"),
    onClear: () => path.setPath(null),
  });
  const engine = () =>
    serviceRow({
      name: "VOICEVOX Engine",
      description: "Sings the vocal parts. Started when a song needs it.",
      state: running ? "Running · started by this app" : "Stopped",
      tone: running ? "success" : "neutral",
      version: "0.21.1",
      content: path,
      actions: [
        { label: "Start", disabled: running, onClick: () => { running = true; redraw(); } },
        { label: "Stop", disabled: !running, onClick: () => { running = false; redraw(); } },
        { label: "Restart", disabled: !running },
      ],
      message: running ? "Started in 2.4 s." : undefined,
    });
  const notice = updateNotice({
    version: "2.4.1",
    command: "npm install -g @anthropic-ai/claude-code",
    onUpdate: () => {
      notice.setState("running");
      setTimeout(() => notice.setState("done"), 1500);
    },
  });
  const claude = serviceRow({ name: "Claude Code", state: "Connected · 4 models", tone: "success", version: "2.3.0", trailing: notice });
  const codex = serviceRow({
    name: "Codex",
    state: "Unavailable",
    tone: "warning",
    actions: [{ label: "Check again" }],
    problems: [{ title: "Could not start codex", detail: "codex: command not found (exit 127)" }],
  });
  let first = engine();
  const redraw = () => {
    const next = engine();
    first.replaceWith(next);
    first = next;
  };
  frame.append(first, claude, codex);
  hydrate(frame);
  section.append(frame);
});

// AgentPanel::centred: the composer stands in the middle until the first message.
card("Empty conversation", (section) => {
  const frame = document.createElement("div");
  frame.className = "studio-history";
  frame.style.cssText = "display: flex; flex-direction: column; height: 380px";
  const composer = `
    <div class="at-composer">
      <textarea rows="2" placeholder="Describe a change…"></textarea>
      <div class="at-composer__bar">
        <button class="at-button at-button--ghost at-button--sm"><span data-icon="logo-anthropic"></span>Claude Opus 5.5</button>
        <span class="at-spacer"></span>
        <button class="at-button at-button--primary at-button--icon at-composer__send" data-tooltip="Send"><span data-icon="arrow-up"></span></button>
      </div>
    </div>`;
  const empty = () => {
    frame.innerHTML = `
      <div class="at-agent-start">
        <div class="at-agent-start__heading">
          <h2 class="at-title">Arrange this song</h2>
          <p>Describe the change; the agent edits the tracks and you approve each step.</p>
        </div>
        ${composer}
        <div class="at-agent-start__below">
          <button class="at-button at-button--sm">Lift the chorus</button>
          <button class="at-button at-button--sm">Add a bass line</button>
          <button class="at-button at-button--sm">Make it 30 s shorter</button>
        </div>
      </div>`;
    frame.querySelectorAll(".at-agent-start__below .at-button").forEach((b) => b.addEventListener("click", () => started(b.textContent)));
    hydrate(frame);
  };
  const started = (text) => {
    frame.innerHTML = `
      <div class="at-transcript" style="flex: 1; width: 100%; box-sizing: border-box; padding: var(--at-space-lg)"><div class="at-message at-message--user"><div class="at-user-message"></div></div></div>
      <div style="padding: 0 var(--at-space-sm) var(--at-space-sm)">${composer}</div>`;
    frame.querySelector(".at-user-message").textContent = text;
    hydrate(frame);
  };
  empty();
  section.append(frame);
});

// Rating: stars set at once; pressing the last lit star clears them.
card("Rating", (section) => {
  [["Take 1 · 2:04", 4], ["Take 2 · 1:58", 0], ["Take 3 · 2:10", 2]].forEach(([take, stars], index) => {
    const row = document.createElement("div");
    row.className = "at-list-item";
    row.style.justifyContent = "space-between";
    const stars_ = document.createElement("span");
    row.append(take, stars_);
    rating(stars_, { value: stars, label: `Rate take ${index + 1}` });
    section.append(row);
  });
  const unheard = document.createElement("span");
  rating(unheard, { disabled: true });
  section.append(unheard);
});

// ZoomSlider and TileGrid: the slider or Ctrl-wheel over the grid sizes the tiles.
card("Tiles", (section) => {
  const grid = document.createElement("div");
  grid.className = "at-tile-grid";
  grid.style.setProperty("--at-tile-width", "120px");
  ["Lead vocal", "Piano", "Strings", "Bass", "Drums", "Pad"].forEach((name, index) => {
    const tile = document.createElement("div");
    tile.className = "studio-tile";
    tile.innerHTML = `<div class="studio-tile__picture" style="background: var(--at-series-${index % 4})"></div>`;
    tile.append(name);
    grid.append(tile);
  });
  const sizer = document.createElement("div");
  let scale = 1;
  const apply = (next) => {
    scale = Math.min(2.5, Math.max(0.5, next));
    grid.style.setProperty("--at-tile-scale", String(scale));
  };
  const slider = zoomSlider(sizer, { scale, label: "Tiles", onChange: apply });
  grid.addEventListener("wheel", (event) => {
    if (wheelIntent(event) !== "zoom") return;
    const factor = zoomFactor(event.deltaY);
    if (!factor) return;
    event.preventDefault();
    slider.set(scale * factor);
  }, { passive: false });
  section.append(sizer, grid);
});

// Dialog::item and Dialog::field: a list the person reads before answering, and a name that
// keeps the dialog open while it is taken.
card("Dialogs", (section) => {
  const said = document.createElement("p");
  said.className = "at-muted";
  said.textContent = "No version named yet.";
  const exportButton = document.createElement("button");
  exportButton.className = "at-button";
  exportButton.textContent = "Export…";
  exportButton.addEventListener("click", async () => {
    const answer = await openDialog({
      title: "Export with silent parts?",
      icon: "alert",
      body: "These parts will make no sound in the exported file.",
      items: [
        { text: "Strings", detail: "SoundFont Strings.sf2 is missing", tone: "warning" },
        { text: "Choir", detail: "The voice engine is not running", tone: "warning" },
        { text: "Guide vocal", detail: "Muted" },
      ],
      actions: [{ label: "Cancel", value: null }, { label: "Export anyway", value: "export", variant: "primary" }],
    });
    if (answer) said.textContent = "Exported with 3 silent parts.";
  });
  const nameButton = document.createElement("button");
  nameButton.className = "at-button";
  nameButton.textContent = "Name this version…";
  nameButton.addEventListener("click", async () => {
    const answer = await openDialog({
      title: "Name this version",
      field: {
        label: "Name",
        value: "Mix 2",
        check: (text) => (!text.trim() ? "Type a name for this version." : text.trim() === "Mix 2" ? "A version is already called “Mix 2”." : null),
      },
      actions: [{ label: "Cancel", value: null }, { label: "Name", value: "name", variant: "primary" }],
    });
    if (answer?.value) said.textContent = `Named “${answer.text.trim()}”.`;
  });
  const row = document.createElement("div");
  row.className = "row";
  row.append(exportButton, nameButton);
  section.append(row, said);
});

// ModeChip: shown only while a mode is on; a press puts it back to normal.
card("Mode chips", (section) => {
  const row = document.createElement("div");
  row.className = "row";
  row.append(
    modeChip({ label: "MIDI +1 oct", tooltip: "Back to the keyboard's own octave" }),
    modeChip({ label: "Voice input", icon: "mic", tone: "warning" }),
  );
  hydrate(row);
  section.append(row);
});

// AddableGroup: the techniques a clip plays with, and an Add menu for the rest.
card("Techniques", (section) => {
  const all = ["Vibrato", "Legato", "Pizzicato", "Tremolo", "Harmonics"];
  let used = ["Vibrato", "Legato"];
  const root = document.createElement("div");
  const row = (name) => {
    const line = document.createElement("div");
    line.className = "row";
    line.style.flexWrap = "nowrap";
    line.innerHTML = `<span style="width: 90px"></span><input class="at-slider" type="range" min="0" max="1" step="0.01" value="0.4" style="flex: 1">`;
    line.firstChild.textContent = name;
    return line;
  };
  const state = () => ({ rows: used.map(row), offers: all.filter((name) => !used.includes(name)) });
  const group = addableGroup(root, {
    title: "Techniques",
    addLabel: "Add technique",
    empty: "Plays the notes as written.",
    ...state(),
    onAdd: (index) => {
      used = [...used, all.filter((name) => !used.includes(name))[index]];
      group.update(state());
    },
    onRemove: (index) => {
      used = used.filter((_, at) => at !== index);
      group.update(state());
    },
  });
  section.append(root);
});

// viz::ChromaWheel and viz::Spectrogram: a held C major chord turning to G7, and a rising sweep.
card("Analysis", (section) => {
  const row = document.createElement("div");
  row.className = "row";
  row.style.flexWrap = "nowrap";
  const wheel = document.createElement("canvas");
  wheel.style.cssText = "width: 200px; height: 200px; flex: none";
  const picture = document.createElement("canvas");
  picture.style.cssText = "width: 100%; height: 200px; min-width: 0";
  row.append(wheel, picture);
  section.append(row);
  requestAnimationFrame(() => {
    const rings = Array.from({ length: 8 }, (_, ring) => {
      const levels = new Array(12).fill(0.08);
      for (const pitch of ring < 5 ? [0, 4, 7] : [7, 11, 2, 5]) levels[pitch] = 0.55 + ring * 0.05;
      return levels;
    });
    chromaWheel(wheel, { rings, loudest: 7 });
    const scroll = spectrogram(picture, { rows: 96, columns: 180 });
    for (let frame = 0; frame < 180; frame += 1) {
      const peak = 8 + frame * 0.45;
      scroll.push(Array.from({ length: 96 }, (_, band) => Math.min(1, Math.exp(-((band - peak) ** 2) / 6) + 0.5 * Math.exp(-((band - peak * 1.6) ** 2) / 8) + 0.18 * (1 - band / 96))));
    }
  });
});

// agent::RunCost: the time and tokens a take took; the second is still generating.
card("Run cost", (section) => {
  const row = document.createElement("div");
  row.className = "row";
  const take = (title, cost) => {
    const card_ = document.createElement("div");
    card_.className = "studio-tile";
    card_.append(title, cost);
    return card_;
  };
  const live = runCost({ elapsed: 42, running: true, input: 8120, output: 640 });
  row.append(take("Take 1 · Cloud battle", runCost({ elapsed: 84, input: 12034, output: 2311 })), take("Take 2 · generating", live));
  hydrate(row);
  section.append(row);
  let seconds = 42;
  setInterval(() => {
    if (!live.isConnected) return;
    seconds += 1;
    live.update({ elapsed: seconds, output: 640 + (seconds - 42) * 12 });
  }, 1000);
});

// timeline: TimeAxis, TimelineRuler (BarsBeats / Timecode), TrackHeader and three-state Latch.
card("Timeline", (section) => {
  const axis = timeAxis({ pixelsPerUnit: 32, scrollUnits: 0 });
  let mode = "bars";
  let playhead = 6.0;
  let selected = 1;
  const tracks = [
    { name: "Lead Vocal", subtitle: "Audio · 48 kHz", stripe: "var(--at-category-0)", mute: false, solo: false, armed: false },
    { name: "Camera A", subtitle: "4K 30 fps", stripe: "var(--at-category-2)", mute: false, solo: true, armed: true },
    { name: "Music Bed", subtitle: "Stereo bus", stripe: "var(--at-category-4)", mute: true, solo: false, armed: false },
  ];
  const toggleBar = document.createElement("div");
  toggleBar.className = "row";
  const formatSwitch = document.createElement("div");
  formatSwitch.className = "at-segmented at-segmented--sm";
  formatSwitch.innerHTML = `<button type="button" aria-pressed="true">Bars &amp; beats</button><button type="button">Timecode (30 fps)</button>`;
  const readout = document.createElement("span");
  readout.className = "at-muted";
  readout.style.fontFamily = "var(--at-font-mono)";
  toggleBar.append(formatSwitch, readout);

  const root = document.createElement("div");
  root.className = "at-timeline";
  const top = document.createElement("div");
  top.className = "at-timeline__top";
  const corner = document.createElement("div");
  corner.className = "at-timeline__corner";
  corner.textContent = "Tracks";
  const rulerEl = document.createElement("div");
  top.append(corner, rulerEl);
  const body = document.createElement("div");
  body.className = "at-timeline__body";
  const headersEl = document.createElement("div");
  headersEl.className = "at-timeline__headers";
  const lanesEl = document.createElement("div");
  lanesEl.className = "at-timeline__lanes";
  const headLine = document.createElement("div");
  headLine.className = "at-timeline__playhead";
  lanesEl.append(headLine);
  body.append(headersEl, lanesEl);
  root.append(top, body);

  const currentFormat = () => (mode === "bars" ? timeFormats.barsBeats(4) : timeFormats.timecode(30));
  const ruler = timelineRuler(rulerEl, {
    axis,
    format: currentFormat(),
    playhead,
    loopRange: [4, 12],
    snapStep: 1,
    onSeek: (unit) => {
      playhead = unit;
      redraw();
    },
  });
  const redraw = () => {
    const fmt = currentFormat();
    readout.textContent = fmt.formatPosition(playhead);
    ruler.update({ format: fmt, playhead });
    headLine.style.left = `${axis.unitToX(playhead)}px`;
    headersEl.replaceChildren(
      ...tracks.map((track, idx) =>
        trackHeader({
          name: track.name,
          subtitle: track.subtitle,
          stripe: track.stripe,
          selected: idx === selected,
          onSelect: () => { selected = idx; redraw(); },
          controls: [
            { label: "M", state: track.mute ? "on" : "off", tone: "accent", onClick: () => { track.mute = !track.mute; redraw(); } },
            { label: "S", state: track.solo ? "on" : "off", tone: "warning", onClick: () => { track.solo = !track.solo; redraw(); } },
            { label: "R", state: armLatch(track.armed, idx === selected), tone: "danger", onClick: () => { track.armed = !track.armed; redraw(); } },
          ],
        }),
      ),
    );
  };
  formatSwitch.querySelectorAll("button").forEach((btn, idx) => {
    btn.addEventListener("click", () => {
      mode = idx === 0 ? "bars" : "timecode";
      redraw();
    });
  });
  section.append(toggleBar, root);
  requestAnimationFrame(redraw);
});

// workspace: ProjectTabBar and DockSwitches.
card("Workspace", (section) => {
  let nextId = 3;
  let tabs = [
    { id: "p1", title: "Opening Theme", dirty: true, active: true, tooltip: "/projects/Opening Theme.auris" },
    { id: "p2", title: "Trailer Cut v2", dirty: false, active: false, tooltip: "/projects/Trailer Cut v2.cut" },
  ];
  let openDock = { left: "library", bottom: "editor", right: "agent" };
  const tabsEl = document.createElement("div");
  const switchesEl = document.createElement("div");
  const statusEl = document.createElement("p");
  statusEl.className = "at-muted";

  const redraw = () => {
    tabBar.update({ tabs, hideWhenSingle: false });
    switches.update([
      { id: "library", icon: "folder", tooltip: "Library (Left)", active: openDock.left === "library" },
      { id: "editor", icon: "waveform", tooltip: "Editor (Bottom)", active: openDock.bottom === "editor" },
      { id: "terminal", icon: "terminal", tooltip: "Terminal (Bottom)", active: openDock.bottom === "terminal" },
      { id: "agent", icon: "sparkles", tooltip: "Agent (Right)", active: openDock.right === "agent" },
    ]);
    statusEl.textContent = `Open docks — Left: ${openDock.left || "closed"} · Bottom: ${openDock.bottom || "closed"} · Right: ${openDock.right || "closed"}`;
  };

  const tabBar = projectTabBar(tabsEl, {
    tabs,
    hideWhenSingle: false,
    onSelect: (id) => {
      tabs = tabs.map((t) => ({ ...t, active: t.id === id }));
      redraw();
    },
    onClose: (id) => {
      if (tabs.length <= 1) return;
      tabs = tabs.filter((t) => t.id !== id);
      if (!tabs.some((t) => t.active)) tabs[0].active = true;
      redraw();
    },
    onNew: () => {
      const id = `p${nextId++}`;
      tabs = tabs.map((t) => ({ ...t, active: false })).concat({ id, title: `Untitled ${nextId - 1}`, dirty: false, active: true });
      redraw();
    },
  });

  const switches = dockSwitches(switchesEl, {
    switches: [],
    onToggle: (id) => {
      const edge = id === "library" ? "left" : id === "agent" ? "right" : "bottom";
      openDock[edge] = openDock[edge] === id ? null : id;
      redraw();
    },
  });

  redraw();

  // Interactive docked panel + splitter + detached flush window preview (no double frame).
  let sideWidth = 220;
  let detached = false;
  let dockEdge = "right";
  let dropTarget = null;

  const demoWrap = document.createElement("div");
  demoWrap.style.cssText =
    "position:relative;display:flex;height:220px;border:1px solid var(--at-border);overflow:hidden;background:var(--at-background);margin-top:var(--at-space-sm);";

  const canvasEl = document.createElement("div");
  canvasEl.style.cssText =
    "flex:1;min-width:0;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:var(--at-space-sm);padding:var(--at-space-md);";
  const canvasNote = document.createElement("span");
  canvasNote.className = "at-muted";
  const dropControls = document.createElement("div");
  dropControls.style.cssText = "display:flex;gap:var(--at-space-xs);flex-wrap:wrap;";
  for (const [label, target] of [
    ["No drop", null],
    ["Drop Left", "left"],
    ["Drop Bottom", "bottom"],
    ["Drop Right", "right"],
    ["Drop Detach", "detach"],
  ]) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "at-button at-button--ghost at-button--sm";
    b.textContent = label;
    b.addEventListener("click", () => {
      dropTarget = target;
      overlay.update({ target: dropTarget, previewSize: 140 });
    });
    dropControls.append(b);
  }
  canvasEl.append(canvasNote, dropControls);

  const panelHost = document.createElement("div");
  const splitterEl = document.createElement("div");
  const overlayEl = document.createElement("div");
  const detachedHost = document.createElement("div");
  detachedHost.style.cssText =
    "height:210px;border:1px solid var(--at-border);overflow:hidden;box-shadow:var(--at-shadow-medium);margin-top:var(--at-space-sm);";

  const makeTerminalBody = () => {
    const term = document.createElement("div");
    term.className = "at-terminal at-terminal--flush";
    term.style.flex = "1";
    const bar = document.createElement("div");
    bar.className = "at-terminal__toolbar";
    bar.textContent = "Codex · Effort: Auto";
    const body = document.createElement("div");
    body.className = "at-terminal__body";
    body.style.cssText = "padding:var(--at-space-sm);font-size:var(--at-size-xs);";
    body.textContent = "$ codex --ready  (flush: no double frame when detached)";
    term.append(bar, body);
    return term;
  };

  const overlay = dockDropOverlay(overlayEl, { target: null, previewSize: 140 });
  const splitter = dockSplitter(splitterEl, {
    dock: "right",
    size: sideWidth,
    available: 420,
    constraints: { minSide: 140, maxSide: 360 },
    onResize: (next) => {
      sideWidth = next;
      syncWorkspaceDemo();
    },
    onReset: () => {
      sideWidth = 220;
      syncWorkspaceDemo();
    },
  });

  const panelCtrl = dockPanel(panelHost, {
    title: "Agent",
    presentation: dockEdge,
    iconName: "sparkles",
    bordered: false,
    allowedDocks: ["left", "right"],
    onMoveDock: (next) => {
      dockEdge = next;
      syncWorkspaceDemo();
    },
    onDetach: () => {
      detached = true;
      syncWorkspaceDemo();
    },
    onClose: () => {
      detached = false;
      syncWorkspaceDemo();
    },
    content: makeTerminalBody(),
  });

  const detachedCtrl = detachedWindowFrame(detachedHost, {
    title: "Agent",
    onReattach: () => {
      detached = false;
      syncWorkspaceDemo();
    },
    content: null,
  });

  const syncWorkspaceDemo = () => {
    canvasNote.textContent = detached
      ? "Agent panel is detached in its own window below (flush, zero double frame)"
      : `Canvas · Agent docked ${dockEdge} (${Math.round(sideWidth)} px — drag splitter or double-click to reset)`;
    splitter.update({ dock: dockEdge, size: sideWidth, available: 420 });
    if (detached) {
      panelHost.style.width = "";
      panelCtrl.update({ presentation: "detached", content: makeTerminalBody() });
      detachedHost.hidden = false;
      detachedCtrl.update({ title: "Agent", content: panelHost });
      demoWrap.replaceChildren(canvasEl, overlayEl);
    } else {
      detachedHost.hidden = true;
      panelHost.style.width = `${sideWidth}px`;
      panelCtrl.update({ presentation: dockEdge, content: makeTerminalBody() });
      if (dockEdge === "left") {
        demoWrap.replaceChildren(panelHost, splitterEl, canvasEl, overlayEl);
      } else {
        demoWrap.replaceChildren(canvasEl, splitterEl, panelHost, overlayEl);
      }
    }
  };
  syncWorkspaceDemo();

  section.append(tabsEl, switchesEl, statusEl, demoWrap, detachedHost);
});

// CommandPalette + AppMenuBar: bilingual fuzzy search & responsive title-bar menus.
card("Command palette & App menu", (section) => {
  const said = document.createElement("p");
  said.className = "at-muted";
  said.textContent = "Open the command palette or use the hamburger / pinned menu bar.";

  const menuHost = document.createElement("div");
  appMenuBar(menuHost, {
    sections: [
      {
        label: "File",
        pinned: true,
        items: [
          { label: "New Project", shortcut: "Ctrl+N", command: "file.new" },
          { label: "Save", shortcut: "Ctrl+S", command: "file.save" },
          "separator",
          { label: "Export…", shortcut: "Ctrl+E", command: "file.export" },
        ],
      },
      {
        label: "Edit",
        pinned: true,
        items: [
          { label: "Undo", shortcut: "Ctrl+Z", command: "edit.undo" },
          { label: "Redo", shortcut: "Ctrl+Shift+Z", command: "edit.redo" },
        ],
      },
      {
        label: "View",
        pinned: true,
        items: [
          { label: "Inspector", checked: true, command: "view.inspector" },
          { label: "Command Palette", shortcut: "Ctrl+Shift+P", command: "view.palette" },
        ],
      },
      {
        label: "Transport",
        pinned: false,
        items: [
          { label: "Play / Pause", shortcut: "Space", command: "transport.play" },
        ],
      },
    ],
    onRun: (cmd) => {
      said.textContent = `Menu ran: ${cmd}`;
    },
  });

  const openPalette = () =>
    openCommandPalette({
      entries: [
        { command: "file.save", group: "File", label: "Save Project", shortcut: "Ctrl+S", alias: "ファイル 保存" },
        { command: "file.export", group: "ファイル", label: "書き出し", shortcut: "Ctrl+E", alias: "File Export Video" },
        { command: "edit.undo", group: "Edit", label: "Undo", shortcut: "Ctrl+Z" },
        { command: "view.theme", group: "View", label: "Toggle Dark / Light", shortcut: "Ctrl+Shift+T" },
      ],
      onRun: (cmd) => {
        said.textContent = `Palette ran: ${cmd}`;
      },
    });

  const trigger = document.createElement("button");
  trigger.className = "at-button";
  trigger.innerHTML = `<span data-icon="search"></span>Open Command Palette`;
  trigger.addEventListener("click", openPalette);

  const row = document.createElement("div");
  row.className = "row";
  row.append(menuHost, trigger);
  section.append(row, said);

  if (new URLSearchParams(location.search).has("palette")) {
    requestAnimationFrame(openPalette);
  }
});

// Select dropdown, ChoiceGroup & Link.
card("Select, choice group & link", (section) => {
  const said = document.createElement("p");
  said.className = "at-muted";
  said.textContent = "Codec: h264 · Resolution: 1080p";
  let codec = "h264";
  let res = "1080p";
  const update = () => (said.textContent = `Codec: ${codec} · Resolution: ${res}`);

  const selectHost = document.createElement("div");
  selectDropdown(selectHost, {
    selected: codec,
    options: [
      { value: "h264", label: "H.264 (MP4)", detail: "Widest compatibility" },
      { value: "hevc", label: "H.265 / HEVC", detail: "Smaller files, 10-bit capable" },
      { value: "prores", label: "Apple ProRes 422", detail: "Editing mezzanine" },
      { value: "av1", label: "AV1", detail: "High efficiency, slower encode", disabled: true },
    ],
    onChange: (val) => {
      codec = val;
      update();
    },
  });

  const choicesHost = document.createElement("div");
  choiceGroup(choicesHost, {
    selected: res,
    options: [
      { value: "720p", label: "720p" },
      { value: "1080p", label: "1080p" },
      { value: "1440p", label: "1440p" },
      { value: "4k", label: "4K UHD" },
      { value: "vertical", label: "9:16 Vertical" },
    ],
    onChange: (val) => {
      res = val;
      update();
    },
  });

  const link = document.createElement("a");
  link.className = "at-link";
  link.href = "https://github.com/uthree/atelier";
  link.target = "_blank";
  link.rel = "noreferrer";
  link.innerHTML = `Atelier documentation <span data-icon="external-link"></span>`;

  const row = document.createElement("div");
  row.className = "row";
  row.append(selectHost, link);
  section.append(row, choicesHost, said);

  if (new URLSearchParams(location.search).has("select")) {
    requestAnimationFrame(() => {
      section.scrollIntoView({ block: "center" });
      selectHost.querySelector("button")?.click();
    });
  }
});
