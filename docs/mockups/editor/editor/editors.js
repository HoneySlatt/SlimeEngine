// What a tile can show: one entry an editor, with its tab, what its tile's head
// holds beside the tab, and its body. An editor without a body here is named with its stage.

window.EDITORS = (() => {
  const K = window.KIT;
  const { ic, stg, esc, D } = K;

  const ib = (icon, title, extra = "") => `<button class="ib" title="${title}"${extra}>${ic(icon)}</button>`;
  const find = (placeholder, cls = "", title = "") => `<label class="find ${cls}"${title ? ` title="${title}"` : ""}>${ic("search")}<span class="ell">${placeholder}</span></label>`;

  // --- The level's view ------------------------------------------------------------------------

  // The axes as the camera sees them, in the view's corner.
  const axes = `<svg class="axes" viewBox="-30 -30 60 60"><g><line x2="19" y2="9" class="x"/><line x2="-18" y2="10" class="z"/><line y2="-21" class="y"/><circle cx="19" cy="9" r="6.5" class="x"/><circle cx="-18" cy="10" r="6.5" class="z"/><circle cy="-21" r="6.5" class="y"/><text x="19" y="12">X</text><text x="-18" y="13">Z</text><text y="-18">Y</text></g></svg>`;

  // What the pointer does in the view. The tools that paint or draw in the level are modes of its
  // view, so that each does not ask for a panel.
  const MODES = [["place", "Place", "move-3d", ""], ["collide", "Colliders", "cuboid", "7"], ["tiles", "Tile map", "grid-3x3", "7b"], ["light", "Lights", "lightbulb", "9a"], ["walk", "Navigation", "route", "9b"], ["ground", "Terrain", "mountain", "10a"]];
  const modes = (S) => {
    const list = MODES.filter(([, , , stage]) => K.inScope(stage));
    if (list.length < 2) return "";
    const [, name] = list.find(([id]) => id === (S.mode || "place")) || list[0];
    return `<div class="mode"><button class="tx bd${S.over === "modes" ? " on" : ""}" data-act="over" data-v="modes" title="What the pointer does in the view">${name}${ic("chevron-down")}</button>${stg("7")}${S.over === "modes" ? `<div class="pop modes">${list.map(([id, label, icon, stage]) => `<button class="mi${id === (S.mode || "place") ? " cur" : ""}" data-act="mode" data-v="${id}">${ic(icon)}<span>${label}</span>${stg(stage)}</button>`).join("")}</div>` : ""}</div>`;
  };

  const viewTools = (S) => `
    ${modes(S)}<div class="pill">${K.tools()}</div>
    <div class="pill"><button class="tl on" title="Snap">${ic("magnet")}</button><button class="tx" title="The axes of the handles">World${ic("chevron-down")}</button></div>
    <span class="sp"></span>
    <div class="pill"><button class="tx" title="What the view shows">Lit${ic("chevron-down")}</button><button class="tx mono speed" title="The speed of the flight">4 m/s</button></div>
    ${ib("columns-3", "Two views")}`;

  const viewBody = (S) => {
    const shot = S.ws === "sequence" ? `<div class="bars"></div><span class="vchip">${ic("video")}Through the camera, shot 2</span>` : "";
    const toast = S.over === "toast" ? `<div class="toast"><span class="ti">${ic("circle-alert")}</span><div><b>brick_normal was not cooked</b><p>3 000 × 3 000 is not a multiple of 4. The last cooked one stays in use.</p><div class="ta"><button class="bt" data-act="open" data-v="console">Show in the console</button><button class="bt ghost" data-act="over" data-v="">Dismiss</button></div></div></div>` : "";
    return K.viewport(`${shot}${S.ws === "level" ? `<div class="axes-w">${axes}</div>` : ""}${toast}${S.sit === "recover" ? window.STATES.recovered() : S.sit === "changed" ? window.STATES.changed() : ""}${S.ws === "level" ? window.AGENT.over() : ""}`, S.ws === "level" ? window.AGENT.under() : "", window.AGENT.touched());
  };

  // --- Assets ------------------------------------------------------------------------------------

  const TYPES = { mesh: "box", prefab: "package", material: "palette", texture: "image" };
  const assetsBody = () => `<div class="fassets">
    <div class="as-side">${D.FOLDERS.filter((f) => K.inScope(f[3])).map(([name, depth, open, stage]) => `<div class="fold${name === "meshes" ? " sel" : ""}" style="--depth:${depth}">${ic(open || name === "meshes" ? "folder-open" : "folder")}<span class="ell">${name}</span>${stg(stage)}</div>`).join("")}</div>
    <div class="as-grid">${D.ASSETS.map(([name, type, index], n) => `<div class="tile t-${type}${n === 0 ? " sel" : ""}" tabindex="0"${type === "material" ? ` data-act="material"` : ""} title="${name}, ${type}">${K.thumb(index)}<span class="tl-n">${ic(TYPES[type])}<span class="ell">${name}</span></span></div>`).join("")}</div>
  </div>`;

  // --- The material's graph ------------------------------------------------------------------------

  // [id, x, y, title, family, rows, flags]; a row: [side, name, value, type].
  const NODES = [
    ["uv", 0, 236, "UV", "in", [["out", "uv", "", "vec"], ["val", "scale", "2.00"]]],
    ["color", 216, 0, "Texture", "in", [["out", "color", "", "color"], ["in", "uv", "", "vec"], ["file", "brick_color"]]],
    ["rough", 216, 178, "Texture", "in", [["out", "value", "", "num"], ["in", "uv", "", "vec"], ["file", "brick_roughness"]]],
    ["normal", 216, 356, "Texture", "in", [["out", "normal", "", "vec"], ["in", "uv", "", "vec"], ["file", "brick_normal"]], "bad"],
    ["noise", 216, 540, "Noise", "in", [["out", "value", "", "num"], ["in", "uv", "", "vec"], ["val", "scale", "4.00"]]],
    ["mix", 494, 8, "Mix", "op", [["out", "color", "", "color"], ["in", "a", "", "color"], ["in", "b", "#5F6B45", "color"], ["in", "amount", "", "num"]]],
    ["remap", 494, 196, "Remap", "op", [["out", "value", "", "num"], ["in", "value", "", "num"], ["val", "to least", "0.60"], ["val", "to most", "0.95"]], "sel"],
    ["surface", 782, 226, "Surface", "end", [["in", "base_color", "", "color"], ["in", "metallic", "0.00", "num"], ["in", "roughness", "", "num"], ["in", "normal", "", "vec"], ["in", "occlusion", "1.00", "num"], ["in", "emissive", "#000000", "color"]]],
  ];
  const WIRES = [["uv", "uv", "color", "uv"], ["uv", "uv", "rough", "uv"], ["uv", "uv", "normal", "uv"], ["uv", "uv", "noise", "uv"], ["color", "color", "mix", "a"], ["noise", "value", "mix", "amount"], ["rough", "value", "remap", "value"], ["mix", "color", "surface", "base_color"], ["remap", "value", "surface", "roughness"], ["normal", "normal", "surface", "normal"]];
  const WIDTH = 176, HEAD = 30, ROW = 26;
  const port = (id, name, side) => {
    const [, x, y, , , rows] = NODES.find((n) => n[0] === id);
    const index = rows.findIndex((r) => r[0] === side && r[1] === name);
    return [side === "out" ? x + WIDTH : x, y + HEAD + ROW * index + ROW / 2 + 1, rows[index][3]];
  };
  const graphBody = () => {
    const wires = WIRES.map(([a, out, b, into]) => {
      const [x1, y1, type] = port(a, out, "out"), [x2, y2] = port(b, into, "in");
      const bend = Math.max(36, (x2 - x1) * 0.5);
      return `<path class="w-${type}" d="M${x1} ${y1}C${x1 + bend} ${y1} ${x2 - bend} ${y2} ${x2} ${y2}"/>`;
    }).join("");
    const nodes = NODES.map(([, x, y, title, family, rows, flag]) => `<div class="node n-${family}${flag ? " " + flag : ""}" style="left:${x}px;top:${y}px" tabindex="0">
      <header>${ic({ in: title === "UV" ? "grid-3x3" : title === "Noise" ? "audio-waveform" : "image", op: "sliders-horizontal", end: "circle-dot" }[family])}<span>${title}</span>${flag === "bad" ? `<span class="nbad" title="3 000 × 3 000 is not a multiple of 4: the last cooked one is in use">${ic("circle-alert")}</span>` : ""}</header>
      ${rows.map(([side, name, val, type]) => side === "file" ? `<div class="nr"><span class="nfile">${esc(name)}</span></div>` : `<div class="nr r-${side}">${side !== "val" ? `<i class="pt p-${type}"></i>` : ""}<span>${name}</span>${val ? (val[0] === "#" ? `<span class="nsw" style="background:${val}"></span>` : `<span class="nval mono">${val}</span>`) : ""}</div>`).join("")}
    </div>`).join("");
    return `<div class="graph"><div class="world"><svg viewBox="0 0 960 676" width="960" height="676">${wires}</svg>${nodes}</div>
      <div class="gk"><span><i class="pt p-color"></i>Color</span><span><i class="pt p-vec"></i>Vector</span><span><i class="pt p-num"></i>Number</span></div></div>`;
  };

  // --- The state machine ------------------------------------------------------------------------------

  // [id, x, y, name, what it plays, icon, flags]; the figure runs: Move is the state it is in.
  const STATES = [
    ["entry", 24, 252, "Entry", "", "log-in", "small"], ["idle", 190, 238, "Idle", "idle.clip", "person-standing", ""],
    ["move", 480, 238, "Move", "walk, run by speed", "footprints", "is-in"], ["jump", 480, 40, "Jump", "jump.clip", "arrow-up", ""],
    ["fall", 770, 140, "Fall", "fall.clip, looped", "arrow-down", ""], ["land", 770, 336, "Land", "land.clip", "arrow-down-to-line", ""],
    ["hit", 335, 436, "Hit", "hit.clip", "zap", ""],
  ];
  // [from, side, to, side, condition, where its label stands along it, flag]; a side: [x, y] in shares.
  const MOVES = [
    ["entry", [1, 0.5], "idle", [0, 0.5], "", 0.5], ["idle", [1, 0.32], "move", [0, 0.32], "speed > 0.1", 0.5, "sel"], ["move", [0, 0.7], "idle", [1, 0.7], "speed < 0.1", 0.5],
    ["move", [0.5, 0], "jump", [0.5, 1], "jump", 0.5], ["idle", [0.6, 0], "jump", [0, 0.5], "jump", 0.5], ["jump", [1, 0.5], "fall", [0.3, 0], "at its end", 0.5],
    ["fall", [0.5, 1], "land", [0.5, 0], "grounded", 0.5], ["land", [0, 0.5], "move", [0.8, 1], "at its end", 0.5], ["idle", [0.6, 1], "hit", [0.2, 0], "hit", 0.5], ["move", [0.3, 1], "hit", [0.8, 0], "hit", 0.5],
  ];
  const statesBody = () => {
    const size = (s) => (s[6] === "small" ? [96, 36] : [176, 64]);
    const point = (id, [sx, sy]) => { const s = STATES.find((e) => e[0] === id), [w, h] = size(s); return [s[1] + w * sx, s[2] + h * sy]; };
    const wires = MOVES.map(([a, from, b, to, , , flag]) => {
      const [x1, y1] = point(a, from), [x2, y2] = point(b, to), long = Math.hypot(x2 - x1, y2 - y1), ux = (x2 - x1) / long, uy = (y2 - y1) / long;
      const ex = x2 - ux * 3, ey = y2 - uy * 3, bx = ex - ux * 9, by = ey - uy * 9;
      return `<g class="tr-w${flag ? " " + flag : ""}"><path d="M${x1 + ux * 3} ${y1 + uy * 3}L${bx} ${by}"/><polygon points="${ex},${ey} ${bx - uy * 5},${by + ux * 5} ${bx + uy * 5},${by - ux * 5}"/></g>`;
    }).join("");
    const labels = MOVES.filter((m) => m[4]).map(([a, from, b, to, when, t, flag]) => {
      const [x1, y1] = point(a, from), [x2, y2] = point(b, to);
      return `<button class="when mono${flag ? " " + flag : ""}" style="left:${x1 + (x2 - x1) * t}px;top:${y1 + (y2 - y1) * t}px">${esc(when)}</button>`;
    }).join("");
    const states = STATES.map((s) => { const [, x, y, name, plays, icon, flag] = s, [w, h] = size(s); return `<div class="state ${flag}" style="left:${x}px;top:${y}px;width:${w}px;height:${h}px" tabindex="0">${ic(icon)}<div><b>${name}</b>${plays ? `<span class="ell">${plays}</span>` : ""}</div>${flag === "is-in" ? `<i class="run"></i>` : ""}</div>`; }).join("");
    return `<div class="graph"><div class="world"><svg viewBox="0 0 960 676" width="960" height="676">${wires}</svg>${labels}${states}</div>
      <div class="gk"><span><i class="sq-now"></i>The state it is in</span><span><i class="sq-sel"></i>Selected</span></div></div>`;
  };
  const moveInspector = () => `<div class="insp"><div class="ih"><span class="kind fam-logic">${ic("arrow-right")}</span><div class="ih-t"><div class="ih-name">Idle to Move</div><div class="ih-id mono">hero.states</div></div></div>` +
    [
      { name: "Condition", icon: "waypoints", family: "geometry", fields: [["speed", "enum", { v: "Greater than" }, {}], ["value", "num", { v: "0.10", unit: "m/s" }, {}]] },
      { name: "Blend", icon: "blend", family: "geometry", note: "Both clips keep their feet in step while one takes over from the other.", fields: [["time", "num", { v: "0.15", unit: "s" }, {}], ["curve", "enum", { v: "Ease in and out" }, {}], ["feet in step", "bool", { v: true }, {}], ["can be cut", "bool", { v: true }, {}]] },
    ].map(K.component).join("") + `</div>`;
  const poseBody = () => `<div class="pose"><div class="runner" role="img" aria-label="The figure runs"></div>
    <div class="knobs">${[["speed", "4.2", 70], ["turn", "0.10", 55]].map(([name, v, p]) => `<label class="kn"><span>${name}</span><span class="num range" tabindex="0" style="--p:${p}%"><span class="fill"></span><span class="nv">${v}</span></span></label>`).join("")}</div></div>`;

  // The selected node's own fields, in the inspector's shape.
  const nodeInspector = () => `<div class="insp"><div class="ih"><span class="kind fam-logic">${ic("sliders-horizontal")}</span><div class="ih-t"><div class="ih-name">Remap</div><div class="ih-id mono">brick.material</div></div></div>` +
    [
      { name: "Range", icon: "arrow-left-right", family: "geometry", fields: [["from least", "num", { v: "0.00" }, {}], ["from most", "num", { v: "1.00" }, {}], ["to least", "range", { v: "0.60", p: 60 }, {}], ["to most", "range", { v: "0.95", p: 95 }, {}], ["clamp", "bool", { v: true }, {}]] },
      { name: "Instance", icon: "copy", family: "geometry", note: "A value offered to instances can change on each entity without another pipeline.", fields: [["offered as", "text", { v: "roughness" }, {}], ["group", "enum", { v: "Surface" }, {}]] },
    ].map(K.component).join("") + `</div>`;

  // While the game runs, the inspector reads the level, which is edited, or the game, where nothing is
  // typed in: a value that the game changed can be kept, which makes it a step of the level (M6c.5f), and
  // the rest goes with the game when it stops.
  const GAME = { "crate-s": { translation: { x: "0.64", y: "0.35", z: "0.41" }, rotation: { x: "31", y: "90", z: "0" } }, "lamp2-light": { intensity: { v: "268" } } };
  const playInspector = (S) => {
    if (S.play === "stopped") return K.inspector();
    const game = S.vals === "game", live = GAME[S.sel[0]] || {};
    const read = (c) => ({ ...c, fields: c.fields.map(([name, type, v, flags]) => (live[name] ? [name, type, { ...v, ...live[name] }, { live: true, ro: true }] : [name, type, v, { ro: true }])) });
    return `<div class="duo"><div class="vals" role="tablist"><button class="${game ? "" : "on"}" data-act="values" data-v="level" role="tab">Level</button><button class="g${game ? " on" : ""}" data-act="values" data-v="game" role="tab">${ic("radio")}Game</button></div>${game ? K.inspector({ read }) : K.inspector()}</div>`;
  };

  // --- The sequencer -------------------------------------------------------------------------------

  const LENGTH = 12;
  const pc = (t) => (t / LENGTH) * 100;
  const clip = (from, to, name, cls = "", inner = "") => `<div class="clip ${cls}" tabindex="0" style="left:${pc(from)}%;width:${pc(to - from)}%" title="${name}, ${from} s to ${to} s">${inner}<span class="ell">${name}</span></div>`;
  const keys = (times) => times.map((t) => `<span class="ky${t === 4.2 ? " on" : ""}" style="left:${pc(t)}%">${ic("diamond")}</span>`).join("");
  const wave = (() => {
    let d = "";
    for (let i = 0; i <= 240; i++) { const h = (Math.abs(Math.sin(i * 0.31) * Math.sin(i * 0.083)) * 0.8 + 0.12) * 11; d += `M${i} ${13 - h}V${13 + h}`; }
    return `<svg class="wave" viewBox="0 0 240 26" preserveAspectRatio="none"><path d="${d}"/></svg>`;
  })();
  const TRACKS = [
    ["Shots", "clapperboard", "prefab", `${clip(0, 4.2, "1 · wide", "c-shot")}${clip(4.2, 9, "2 · the ring", "c-shot on")}${clip(9, 12, "3 · lamp 2", "c-shot")}`],
    ["camera", "video", "camera", keys([0, 4.2, 6.6, 9, 12]), "translation"],
    ["lamp 2/light", "lightbulb", "light", `<svg class="curve" viewBox="0 0 1200 30" preserveAspectRatio="none"><path d="M0 24C200 24 260 24 420 22S640 4 760 5S1000 20 1200 21"/></svg>${keys([0, 4.2, 7.6, 12])}`, "intensity"],
    ["crate small", "box", "geometry", keys([4.2, 5.4, 6.1]), "rotation"],
    ["ambience", "volume-2", "sound", clip(0.6, 11.4, "wind.ogg", "c-sound", wave)],
    ["pickup glow", "sparkles", "logic", clip(5.8, 8.4, "sparks", "c-fx")],
    ["Events", "zap", "logic", `<span class="ev" style="left:${pc(6.6)}%">${ic("flag")}ring taken</span>`],
  ];
  // The run's clip, in frames of a loop of 0.72 s; a length of 12 stands for the whole loop.
  const CLIP = [
    ["Steps", "footprints", "logic", `<span class="ev" style="left:${pc(2.2)}%">${ic("volume-2")}left</span><span class="ev" style="left:${pc(8.2)}%">${ic("volume-2")}right</span>`],
    ["left foot", "arrow-down-to-line", "prefab", clip(2.2, 4.9, "on the ground", "c-shot"), "contact"],
    ["right foot", "arrow-down-to-line", "prefab", clip(8.2, 10.9, "on the ground", "c-shot"), "contact"],
    ["hips", "bone", "geometry", keys([0, 1.5, 3, 4.5, 6, 7.5, 9, 10.5, 12]), "height"],
    ["root", "move", "light", `<svg class="curve" viewBox="0 0 1200 30" preserveAspectRatio="none"><path d="M0 14C100 8 200 8 300 14S500 20 600 14S800 8 900 14S1100 20 1200 14"/></svg>`, "speed"],
  ];
  const timeline = (tracks, marks, now, label) => `<div class="seq">
    <div class="sq-names"><div class="sq-ruler"></div>${tracks.map(([name, icon, family, , what]) => `<div class="sq-n">${ic(icon, `fam-${family}`)}<span class="ell">${name}</span>${what ? `<span class="what">${what}</span>` : ""}</div>`).join("")}</div>
    <div class="sq-lanes"><div class="sq-ruler">${marks.map((mark, n) => `<span class="mono" style="left:${pc((n * LENGTH) / marks.length)}%">${mark}</span>`).join("")}</div>
      ${tracks.map((t) => `<div class="sq-l">${t[3]}</div>`).join("")}
      <div class="now" style="left:${pc(now)}%"><b class="mono">${label}</b></div></div>
  </div>`;
  const sequencerBody = () => timeline(TRACKS, Array.from({ length: LENGTH }, (_, s) => `0:${String(s).padStart(2, "0")}`), 5.2, "0:05.20");
  const clipBody = () => timeline(CLIP, ["0", "0.12", "0.24", "0.36", "0.48", "0.60"], 3.5, "0.21 s");

  // --- The profiler ---------------------------------------------------------------------------------
  // Its figures are invented; its spans and passes have the engine's own names.

  const BUDGET = 4.17;
  const FRAMES = Array.from({ length: 180 }, (_, i) => {
    const n = Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1;
    return i === 121 ? 5.92 : i === 47 || i === 48 ? 4.6 + n * 0.3 : 3.05 + n * 0.55 + 0.2 * Math.sin(i / 14);
  });
  const LANES = [
    ["Main", [[0, 5.92, "frame", 0], [0.05, 0.62, "update", 1], [0.72, 1.36, "fixed_step", 1], [2.12, 1.38, "fixed_step", 1, "sel"], [3.55, 0.84, "extract", 1], [4.44, 0.58, "submit", 1], [5.06, 0.82, "present", 1, "wait"], [0.78, 0.7, "physics", 2], [1.5, 0.5, "animation", 2], [2.18, 0.72, "physics", 2], [2.92, 0.5, "animation", 2]], 3],
    ...[0, 1, 2, 3, 4, 5].map((n) => {
      const less = [0, 0.06, 0.02, 0.11, 0.05, 0.14][n];
      const spans = [[0.1 + less / 2, 0.5 - less, "scripts", 0], [0.8, 0.62 - less, "contacts", 0], [2.2, 0.66 - less, "contacts", 0], [3.6, 0.7 - less, "cull", 0]];
      if (n % 2) spans.push([1.52, 0.42, "pose", 0], [2.94, 0.42, "pose", 0]);
      return [`Job ${n + 1}`, [...spans, [4.36, 1.5, "idle", 0, "wait"]], 1];
    }),
    ["GPU", [[1.9, 0.74, "shadow map", 0, "gpu"], [2.66, 0.3, "depth", 0, "gpu"], [2.98, 1.32, "opaque", 0, "gpu"], [4.32, 0.22, "sky", 0, "gpu"], [4.56, 0.4, "bloom", 0, "gpu"], [4.98, 0.3, "tone mapping", 0, "gpu"]], 1],
  ];
  const SPAN = 6;
  const profilerBody = () => `<div class="prof">
    <div class="fr-h"><span>Frames</span><span class="lg">each bar a frame, its height its time</span><span class="sp"></span><span class="lg">Invented figures</span></div>
    <div class="frames"><div class="bud" style="bottom:${(BUDGET / 6.4) * 100}%"><span class="mono">4.17 ms, 240 Hz</span></div>${FRAMES.map((t, i) => `<i class="${i === 121 ? "sel" : ""}${t > BUDGET ? " over" : ""}" style="height:${(t / 6.4) * 100}%" title="Frame ${8291 + i}: ${t.toFixed(2)} ms"></i>`).join("")}</div>
    <div class="fr-h"><span>Frame 8 412</span><span class="lg"><i class="k-cpu"></i>Work</span><span class="lg"><i class="k-gpu"></i>GPU pass</span><span class="lg"><i class="k-wait"></i>Waiting</span></div>
    <div class="lanes scrolls"><div class="ln-ruler">${[0, 1, 2, 3, 4, 5].map((ms) => `<span class="mono" style="left:${(ms / SPAN) * 100}%">${ms} ms</span>`).join("")}</div>
      ${LANES.map(([name, spans, rows]) => `<div class="lane" style="--rows:${rows}"><span class="ln-n">${name}</span><div class="ln-b">${spans.map(([from, long, label, row, kind = ""]) => `<div class="spn ${kind}" tabindex="0" style="left:${(from / SPAN) * 100}%;width:${(long / SPAN) * 100}%;--r:${row}" title="${label}: ${long.toFixed(2)} ms"><span class="ell">${label}</span></div>`).join("")}</div></div>`).join("")}
      <div class="ln-over"><i class="bl" style="left:${(BUDGET / SPAN) * 100}%"></i></div></div>
  </div>`;

  const table = (rows, most, unit) => `<div class="tb-l scrolls${rows.some((r) => r[2]) ? " noted" : ""}">${rows.map(([name, value, note = ""]) => `<div class="tr" title="${name}: ${value} ${unit}"><span class="ell">${name}</span><span class="br"><i style="width:${(value / most) * 100}%"></i></span><span class="mono tv">${value.toFixed(unit === "ms" ? 2 : 0)}</span><span class="tu">${unit}</span><span class="tn2">${note}</span></div>`).join("")}</div>`;
  const gpuBody = () => table([["opaque", 1.32, "212 draws"], ["shadow map", 0.74, "4 cascades"], ["bloom", 0.4, ""], ["depth", 0.3, "212 draws"], ["tone mapping", 0.3, ""], ["sky", 0.22, ""]], 1.32, "ms");
  const memoryBody = () => table([["Textures", 412], ["Meshes", 186], ["Shadow atlases", 128], ["Render targets", 96], ["World", 38], ["Sounds", 21]], 412, "MB");
  const frameBody = () => `<div class="fdet scrolls">
    <div class="big"><b>5.92</b><span>ms</span></div><p class="bad">${ic("triangle-alert")}1.75 ms over the budget</p>
    <div class="pairs"><div><span>CPU</span><b>5.10</b><em>ms</em></div><div><span>GPU</span><b>3.28</b><em>ms</em></div><div><span>Fixed steps</span><b>2</b></div><div><span>Usual</span><b>1</b></div></div>
    <h4>Against the frames around it</h4>${table([["fixed_step", 1.38], ["present", 0.21], ["extract", 0.09], ["submit", 0.05], ["update", 0.02]], 1.38, "ms")}
    <h4>Why</h4><p class="why">The frame before ended late, so this one ran two fixed steps instead of one.</p></div>`;

  // --- The list ----------------------------------------------------------------------------------------

  const filters = () => {
    const { warn, error, info } = K.counts();
    return `<span class="sp"></span><div class="pill"><button class="fl on e" title="Errors">${ic("circle-x")}${error}</button><button class="fl on w" title="Warnings">${ic("triangle-alert")}${warn}</button><button class="fl on" title="Information">${ic("info")}${info}</button></div>${ib("trash-2", "Clear")}`;
  };
  // A search opens under its tile's head, as wide as the tile: a head has no room for a name.
  const searches = (S, id, title) => `<button class="ib${S.find === id ? " on" : ""}" data-act="find" data-v="${id}" aria-pressed="${S.find === id}" title="${title}">${ic("search")}</button>`;
  const searched = (S, id, hint, body) => (S.find === id ? `<div class="fcol"><label class="find">${ic("search")}<input class="fin" placeholder="${hint}" spellcheck="false" autocomplete="off"></label>${body}</div>` : body);
  const invented = `<span class="sp"></span><span class="lg">Invented figures</span>`;
  const list = {
    view: { label: () => "yard", icon: "map", dirty: true, name: "Level view", stage: "6c", head: viewTools, body: viewBody },
    hierarchy: { head: (S) => `<span class="sp"></span>${searches(S, "hierarchy", "Find an entity (Ctrl F)")}${ib("plus", "Create an entity (Ctrl Shift N)")}`, body: (S) => searched(S, "hierarchy", "Name, c:component, p:prefab", K.tree({ touched: window.AGENT.touched() })) },
    inspector: { head: (S) => `<span class="sp"></span>${searches(S, "inspector", "Find a field")}${ib("pin", "Keep this entity shown")}`, body: (S) => searched(S, "inspector", "A field's name", S.ws === "material" ? nodeInspector() : S.ws === "animation" ? moveInspector() : playInspector(S)) },
    assets: { head: () => `<span class="crumbs"><span>assets</span>${ic("chevron-right")}<b>meshes</b></span><span class="sp"></span>${find("Search assets", "w200")}${ib("list-filter", "Filter by kind")}${ib("layout-grid", "Grid or list")}`, body: assetsBody },
    console: { head: filters, body: () => K.log({ ask: K.inScope("7") }), badge: () => K.counts().error },
    agent: { label: () => "Agent", icon: "bot", name: "Agent", stage: "7", head: window.AGENT.head, body: window.AGENT.body },
    history: { head: () => `<span class="sp"></span>${ib("undo-2", "Undo (Ctrl Z)")}${ib("redo-2", "Redo (Ctrl Shift Z)")}`, body: () => K.hist() },
    material: { label: () => "brick.material", dirty: true, head: () => `<span class="sp"></span><span class="lg">1 pipeline, 3 values offered to instances</span>${ib("plus", "Add a node")}${ib("maximize", "Frame the graph (F)")}`, body: graphBody },
    preview: { label: () => "Preview", icon: "circle-dot", name: "Material preview", stage: "9b", head: () => `<span class="sp"></span><div class="pill"><button class="tl on" title="Ball">${ic("circle")}</button><button class="tl" title="Cube">${ic("box")}</button><button class="tl" title="Plane">${ic("square")}</button></div>`, body: () => `<div class="prev"><img src="assets/ball.webp" alt="" draggable="false"></div>` },
    sequencer: { label: () => "intro.sequence", dirty: true, head: () => `<div class="pill"><button class="tl" title="To the start">${ic("skip-back")}</button><button class="tl" title="Play the sequence">${ic("play")}</button><button class="tl" title="Loop">${ic("repeat")}</button></div><span class="mono tc" title="Its length">0:12.00</span><span class="sp"></span><button class="tl rec" title="Record what you change as keys">${ic("circle-dot")}</button><div class="pill"><button class="tl on" title="Snap">${ic("magnet")}</button><button class="tx mono">60 / s${ic("chevron-down")}</button></div>${ib("plus", "Add a track")}`, body: sequencerBody },
    states: { label: () => "hero.states", head: () => `<span class="sp"></span><span class="lg">Runs in the preview</span>${ib("plus", "Add a state")}${ib("maximize", "Frame the graph (F)")}`, body: statesBody },
    pose: { label: () => "Preview", icon: "person-standing", name: "Animation preview", stage: "7", head: () => `<span class="sp"></span><div class="pill"><button class="tl on" title="The mesh">${ic("person-standing")}</button><button class="tl" title="The bones">${ic("bone")}</button></div>`, body: poseBody },
    animation: { label: () => "run.clip", head: () => `<div class="pill"><button class="tl" title="To the start">${ic("skip-back")}</button><button class="tl on" title="Pause the clip">${ic("pause")}</button><button class="tl on" title="Loop">${ic("repeat")}</button></div><span class="mono tc" title="Its length">0.72 s</span><span class="sp"></span>${ib("plus", "Add an event")}`, body: clipBody },
    profiler: { head: () => `<span class="sp"></span><div class="pill"><button class="tx on">Capture</button><button class="tx">Last 180 frames${ic("chevron-down")}</button></div>`, body: profilerBody },
    frame: { label: () => "Frame 8 412", icon: "timer", name: "Frame", stage: "7", body: frameBody },
    gpu: { label: () => "GPU passes", icon: "cpu", name: "GPU passes", stage: "7", head: () => invented, body: gpuBody },
    memory: { label: () => "Memory", icon: "database", name: "Memory", stage: "7", head: () => invented, body: memoryBody },
  };

  // Every tool of the roadmap has an entry, drawn or not.
  for (const [id, name, icon, stage] of D.TOOLS) {
    const e = (list[id] ||= { empty: true });
    e.name = name; e.icon ||= icon; e.stage ||= stage;
  }
  for (const e of Object.values(list)) {
    e.label ||= () => e.name;
    e.head ||= () => `<span class="sp"></span>`;
    e.body ||= () => `<div class="void">${ic(e.icon)}<b>${e.name}</b><span>Comes with Stage ${e.stage}. Not drawn in these mock-ups.</span></div>`;
  }
  return list;
})();
