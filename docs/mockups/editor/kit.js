// The mock-up's ground: the state of the page, the content of data.js built as HTML (the tree, the
// inspector, the console, the view), the page's own bar. editor/window.js lays these parts out as the
// editor's window and gives it to `KIT.start`; look/ draws them.

window.KIT = (() => {
  const D = window.DATA;
  let editor = null; // what editor/window.js gives: its `render`, its `acts`, its `key`, its `after`, its `controls`

  // The page's state, kept in the address so that a view can be opened again as it was.
  const S = {
    size: "fill", // "fill", or "1920x1080", "2560x1440", "1280x800"
    zoom: "fit", // "fit" or "full"
    play: "stopped", // "stopped", "playing", "paused"
    speed: "1×",
    sel: ["crate-s"],
    tool: "move",
    stages: false,
    bar: "1", // "0" hides the page's own bar, for a capture of the mock-up alone
    scope: "full", // "full": the editor at the end of Stage 9b; "6c": the panels of Stage 6c alone
    layout: "auto", // how the tiles stand: "columns", "stack", "sides", or by the window's width
    ws: "level", // the workspace
    over: "", // what is open over the tiles: "palette", "map", "modes", "mark", "who", "how", "talks", "toast" or "choose:<tile>"
    max: "", // the tile shown alone
    win: "0", // "1" draws the window's buttons, which a compositor with tiles leaves out
    mode: "", // what the pointer does in the view
    shut: "", // the tiles closed, "workspace:tile" each
    agent: "0", // "1" shows the agent's tile
    eve: "", // what the agent proposes: "preview", "kept" or "refused"
    theme: "dark", // "dark", "light" or "contrast"
    dens: "", // "compact", or the look's own density
    sit: "", // a situation other than a level open and well: "start", "loading", "recover", "changed", "consent", "attached", "asked", "several"
    level: "look", // what the agent attached from outside may do: "look" or "act"
    talk: "", // the agent's tile: "first" opened, "working", "asking", or in trouble: "absent", "signin", "limit", "lost"
    find: "", // the tile whose search is open: "hierarchy" or "inspector"
    at: "", // the tile that has the keys; the first one shown, before any press
    sheet: "0", // "1" shows every part in every state instead of the window
    vals: "level", // what the inspector reads during Play: "level" or "game"
    areas: {}, // what each tile holds, by workspace, once changed
    sz: {}, // the sizes that a border dragged gave
    closed: new Set(D.entities.filter((e) => e.closed).map((e) => e.id)),
    folded: new Set(),
  };
  const KEYS = ["size", "zoom", "play", "tool", "bar", "scope", "layout", "ws", "over", "max", "win", "mode", "vals", "shut", "agent", "eve", "theme", "dens", "sit", "talk", "find", "at", "sheet"];
  const readHash = () => {
    const params = new URLSearchParams(location.hash.slice(1));
    for (const key of KEYS) if (params.has(key)) S[key] = params.get(key);
    if (params.has("sel")) S.sel = params.get("sel").split(",").filter((id) => D.byId[id]);
    if (params.has("stages")) S.stages = params.get("stages") === "1";
  };
  const writeHash = () => {
    const params = new URLSearchParams();
    for (const key of KEYS) params.set(key, S[key]);
    params.set("sel", S.sel.join(","));
    if (S.stages) params.set("stages", "1");
    history.replaceState(null, "", "#" + params.toString());
  };

  const esc = (text) => String(text).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  const ic = (name, cls = "") => `<i class="ic${cls ? " " + cls : ""}" aria-hidden="true">${window.LUCIDE[name] || ""}</i>`;
  const stg = (stage) => (stage ? `<span class="stg${stage === "idea" ? " idea" : ""}" title="${stage === "idea" ? "An idea: not in the roadmap" : "Comes with Stage " + stage}">${stage}</span>` : "");
  // Whether a tool, an entity or a component that a stage brings shows in the scope chosen.
  const inScope = (stage) => S.scope === "full" || !stage || stage === "6c" || stage === "idea";
  const thumb = (index, cls = "th") => `<span class="${cls}" style="--col:${index % 7};--rowi:${Math.floor(index / 7)}"></span>`;
  const selected = () => S.sel.map((id) => D.byId[id]).filter(Boolean);

  // --- The hierarchy -------------------------------------------------------------------------

  // A file is named above its first entity: it holds entities and is in no identity (ADR-0362).
  const tree = (options = {}) => {
    const rows = [];
    let hiddenBelow = Infinity;
    let file = null;
    for (const e of D.entities) {
      if (e.depth > hiddenBelow || !inScope(e.stage)) continue;
      hiddenBelow = Infinity;
      const closed = S.closed.has(e.id);
      if (closed && e.children.length) hiddenBelow = e.depth;
      const kind = D.KINDS[e.kind];
      const newFile = e.depth === 1 && e.file && e.file !== file;
      if (e.depth === 1 && e.file) file = e.file;
      if (newFile) {
        rows.push(`<div class="tree-file" title="These entities are kept in ${esc(e.file)}">${ic("file")}<span>${esc(e.file)}</span></div>`);
      }
      const twisty = e.children.length ? ic(closed ? "chevron-right" : "chevron-down") : "";
      const tags = [
        e.prefab ? `<span class="tag tag-prefab" title="A placement of the prefab ${esc(e.prefab)}">${esc(e.prefab)}</span>` : "",
        e.over ? `<span class="dot-over" title="${e.over} changed from its prefab"></span>` : "",
        e.driven ? `<span class="by by-driven" title="Driven by the game">${ic("joystick")}</span>` : "",
        options.touched?.includes(e.id) ? `<span class="by by-agent" title="The agent would change it">${ic("bot")}</span>` : "",
        e.agent ? `<span class="by by-agent" title="Added by ${esc(e.agent)}">${ic("bot")}</span>` : "",
        stg(e.stage),
      ].join("");
      rows.push(
        `<div class="row${S.sel.includes(e.id) ? " sel" : ""}${e.hidden ? " is-hidden" : ""}${e.depth === 0 ? " is-root" : ""}" role="treeitem" data-act="select" data-id="${e.id}" style="--depth:${e.depth}">` +
          `<span class="tw" data-act="fold" data-id="${e.id}">${twisty}</span>` +
          ic(kind.icon, `kind fam-${kind.family}`) +
          `<span class="nm">${esc(e.name)}</span>${tags}` +
          `<span class="marks"><button class="mk${e.hidden ? " set" : ""}" title="Hide">${ic(e.hidden ? "eye-off" : "eye")}</button>` +
          `<button class="mk${e.locked ? " set" : ""}" title="Lock">${ic(e.locked ? "lock" : "lock-open")}</button></span>` +
          `</div>`,
      );
    }
    return `<div class="tree" role="tree">${rows.join("")}</div>`;
  };

  // --- The inspector -------------------------------------------------------------------------

  const number = (value, unit, axis, extra = "") =>
    `<span class="num${axis ? " ax-" + axis.toLowerCase() : ""}${extra}" tabindex="0">` +
    (axis ? `<b class="ax">${axis}</b>` : "") +
    `<span class="nv">${esc(value)}</span>` +
    (unit ? `<span class="un">${esc(unit)}</span>` : "") +
    `</span>`;

  const value = (label, type, v) => {
    if (type === "vec3") {
      // The engine writes a rotation as yaw, pitch, roll: Y, X, Z.
      const axes = label === "rotation" ? ["Y", "X", "Z"] : ["X", "Y", "Z"];
      return [v.x, v.y, v.z].map((part, index) => number(part, v.unit, axes[index])).join("");
    }
    if (type === "num") return number(v.v, v.unit);
    if (type === "range") return `<span class="num range" tabindex="0" style="--p:${v.p}%"><span class="fill"></span><span class="nv">${esc(v.v)}</span></span>`;
    if (type === "color") return `<span class="color" tabindex="0"><span class="sw" style="--c:${v.v}"></span><span class="hex">${esc(v.v)}</span></span>`;
    if (type === "asset") return `<span class="asset" tabindex="0">${thumb(v.thumb)}<span class="an">${esc(v.v)}</span><button class="pick" title="Pick in the view">${ic("crosshair")}</button></span>`;
    if (type === "enum") return `<span class="enum" tabindex="0"><span>${esc(v.v)}</span>${ic("chevrons-up-down")}</span>`;
    if (type === "bool") return `<span class="check${v.v ? " on" : ""}" tabindex="0">${ic("check")}</span>`;
    if (type === "option") return `<span class="check${v.on ? " on" : ""}" tabindex="0">${ic("check")}</span>` + (v.on ? number(v.v, v.unit) : `<span class="num off"><span class="nv">default</span></span>`);
    return `<span class="text">${esc(v.v)}</span>`;
  };

  const field = ([label, type, v, flags]) =>
    `<div class="f t-${type}${flags.over ? " over" : ""}${flags.ro ? " ro" : ""}${flags.live ? " live-v" : ""}"${flags.over ? ' title="Changed from its prefab"' : flags.live ? ' title="The game changed it: keep it to write it in the level"' : flags.ro ? ' title="Driven by the game: read-only"' : ""}>` +
    `<label>${esc(label)}${type === "vec3" && v.unit ? `<span class="lu">${esc(v.unit)}</span>` : ""}</label><div class="v">${value(label, type, v)}</div>` +
    (flags.live ? `<button class="keep" title="Keep this value in the level">Keep</button></div>` : `<button class="rv" title="Revert to the prefab's value">${ic("rotate-ccw")}</button></div>`);

  const component = (c) => {
    const folded = S.folded.has(c.name);
    return (
      `<section class="comp fam-${c.family}${folded ? " folded" : ""}">` +
      `<header class="comp-h" data-act="comp" data-key="${c.name}">${ic(folded ? "chevron-right" : "chevron-down", "tw")}${ic(c.icon, "ci")}` +
      `<span class="ct">${c.name}</span>${c.variant ? `<span class="cv">${c.variant}${ic("chevron-down")}</span>` : ""}${stg(c.stage)}` +
      `<span class="sp"></span><button class="cm" title="More">${ic("ellipsis")}</button></header>` +
      `<div class="comp-b">${c.note ? `<div class="comp-note">${esc(c.note)}</div>` : ""}${c.fields.map(field).join("")}</div></section>`
    );
  };

  // options.read gives each component as something else shows it, the running game for one.
  const inspector = (options = {}) => {
    const entities = selected();
    if (!entities.length) return `<div class="insp empty"><div class="empty-t">${ic("mouse-pointer-2")}<span>Select an entity to see its components.</span></div></div>`;
    if (entities.length > 1) {
      return `<div class="insp"><div class="ih"><div class="ih-t"><div class="ih-name">${entities.length} entities</div><div class="ih-id mono">${entities.map((e) => esc(e.name)).join(", ")}</div></div></div></div>`;
    }
    const e = entities[0];
    const kind = D.KINDS[e.kind];
    const components = (D.COMPONENTS[e.id] || []).filter((c) => inScope(c.stage)).map(options.read || ((c) => c));
    const changes = components.reduce((count, c) => count + c.fields.filter((f) => f[3].over).length, 0);
    let inside = null;
    for (let p = e; p; p = D.byId[p.parent]) if (p.prefab) { inside = p; break; }
    const chips =
      (inside ? `<span class="chip chip-prefab">${ic("package")}<span>${inside === e ? "prefab " : "in "}${esc(inside.prefab)}</span></span>` : "") +
      (changes ? `<span class="chip chip-over"><span class="dot-over"></span><span>${changes} changed</span><button class="chip-a" title="Take the prefab's values back">Revert</button><button class="chip-a" title="Write the changes into the prefab, for all its placements">Apply</button></span>` : "");
    return (
      `<div class="insp">` +
      `<div class="ih">${ic(kind.icon, `kind fam-${kind.family}`)}<div class="ih-t"><div class="ih-name">${esc(e.name)}</div><div class="ih-id mono ell">${esc(e.identity)}</div></div>` +
      `<button class="ih-m" title="More">${ic("ellipsis")}</button></div>` +
      (chips ? `<div class="ih-chips">${chips}</div>` : "") +
      components.map(component).join("") +
      (options.read ? "" : `<button class="add-comp">${ic("plus")}<span>Add a component</span></button>`) +
      `</div>`
    );
  };

  // --- The asset browser, the console, the history ----------------------------------------------

  // What the console holds by then: a level that opens has said one thing, one just recovered two.
  const lines = () => (S.sit === "loading" ? [["12:04:31", "info", "slime_editor", "opening assets/yard.scene"]] : S.sit === "recover" ? D.LOG.slice(0, 2) : D.LOG);

  // An error and a warning have their icon, the ones that the console counts; the rest a dot.
  const LEVEL = { error: ["Error", "circle-x"], warn: ["Warning", "triangle-alert"], info: ["Information", ""] };
  // options.ask puts a button beside an error, which sends it to the agent.
  const log = (options = {}) =>
    `<div class="log">${lines().map(([time, level, source, message]) => `<div class="ln lv-${level}"><span class="tm">${time}</span><span class="lv" title="${LEVEL[level][0]}">${LEVEL[level][1] ? ic(LEVEL[level][1]) : "<i></i>"}</span><span class="src mono">${source}</span><span class="msg">${esc(message)}</span>${options.ask && level === "error" ? `<button class="ask-b" data-act="attach" data-v="circle-x|the error on brick_normal">${ic("bot")}Ask</button>` : ""}</div>`).join("")}</div>`;

  const hist = () =>
    `<div class="hist">${D.HISTORY.map(([name, author, time, mark]) => `<div class="hs${mark ? " " + mark : ""}"><span class="hd"></span><span class="hn">${esc(name)}</span>${author ? `<span class="ha" title="Made by the agent ${author}">${ic("bot")}${author}</span>` : ""}<span class="ht mono">${time}</span></div>`).join("")}</div>`;

  const counts = () => ({ warn: lines().filter((l) => l[1] === "warn").length, error: lines().filter((l) => l[1] === "error").length, info: lines().filter((l) => l[1] === "info").length });

  // --- The viewport ---------------------------------------------------------------------------

  const shapePath = (shape, cls, attributes = "") => {
    if (shape.circle) return `<circle class="${cls}" cx="${shape.circle[0]}" cy="${shape.circle[1]}" r="${shape.circle[2]}"${attributes}/>`;
    if (shape.ellipse) return `<ellipse class="${cls}" cx="${shape.ellipse[0]}" cy="${shape.ellipse[1]}" rx="${shape.ellipse[2]}" ry="${shape.ellipse[3]}"${attributes}/>`;
    return `<polygon class="${cls}" points="${shape.poly.map((p) => p.join(",")).join(" ")}"${attributes}/>`;
  };

  // The handles that move what is selected, drawn by the engine over the image.
  const handles = ([x, y]) => {
    const arrow = (dx, dy, cls) => {
      const length = Math.hypot(dx, dy);
      const ux = dx / length, uy = dy / length;
      const tipX = x + dx, tipY = y + dy;
      const baseX = tipX - ux * 15, baseY = tipY - uy * 15;
      const head = `${tipX},${tipY} ${baseX - uy * 6},${baseY + ux * 6} ${baseX + uy * 6},${baseY - ux * 6}`;
      return `<line class="${cls}" x1="${x}" y1="${y}" x2="${baseX}" y2="${baseY}"/><polygon class="${cls}" points="${head}"/>`;
    };
    const X = [64, 30], Y = [0, -74], Z = [-62, 34];
    const plane = (a, b, cls) => {
      const p = (s, t) => `${x + a[0] * s + b[0] * t},${y + a[1] * s + b[1] * t}`;
      return `<polygon class="pl ${cls}" points="${p(0.28, 0.28)} ${p(0.5, 0.28)} ${p(0.5, 0.5)} ${p(0.28, 0.5)}"/>`;
    };
    return `<g class="gz">${plane(X, Y, "gz_")}${plane(Z, Y, "gx")}${plane(X, Z, "gy")}${arrow(...Z, "gz_")}${arrow(...X, "gx")}${arrow(...Y, "gy")}<circle class="hub" cx="${x}" cy="${y}" r="4.5"/></g>`;
  };

  // `inner` is laid over what is selected, `under` between the image and it.
  const viewport = (inner = "", under = "", marked = []) => {
    const [width, height] = D.IMAGE;
    const hits = D.entities.filter((e) => D.SHAPES[e.id]).sort((a, b) => a.depth - b.depth).map((e) => shapePath(D.SHAPES[e.id], "hit", ` data-act="select" data-id="${e.id}"`)).join("");
    const outlines = selected().filter((e) => D.SHAPES[e.id]).map((e) => shapePath(D.SHAPES[e.id], "outline under") + shapePath(D.SHAPES[e.id], "outline")).join("");
    const marks = marked.filter((id) => D.SHAPES[id]).map((id) => shapePath(D.SHAPES[id], "marked")).join("");
    const first = selected().find((e) => D.SHAPES[e.id]);
    return (
      `<div class="vp"><img class="shot" src="assets/yard.webp" alt="" draggable="false">${under}` +
      `<svg class="ov" data-act="clear" viewBox="0 0 ${width} ${height}" preserveAspectRatio="xMidYMid slice">${hits}${marks}${outlines}${first && S.tool !== "select" ? handles(D.SHAPES[first.id].pivot) : ""}</svg>${inner}</div>`
    );
  };

  // The style that puts an element of the view at a place of the image.
  const place = (x, y) => {
    const [width, height] = D.IMAGE;
    const scale = `max(100cqw / ${width}, 100cqh / ${height})`;
    return `left:calc(50cqw + ${x - width / 2} * ${scale});top:calc(50cqh + ${y - height / 2} * ${scale})`;
  };

  // --- What a bar holds -----------------------------------------------------------------------

  const menus = () => D.MENUS.map((name) => `<button class="menu">${name}</button>`).join("");

  // Play, Pause, Step and Stop, and the speeds, as the editor has them today.
  const transport = () => {
    const playing = S.play !== "stopped";
    // The word stands on the button that is lit: nothing else in the window says that the game runs.
    const word = (text) => `<span class="lb">${text}</span>`;
    return (
      `<div class="tp">` +
      `<button class="tb tb-play${S.play === "playing" ? " on" : ""}" data-act="play" title="${playing ? "The game runs in its own window; your steps reach it as you make them" : "Play (F5)"}">${ic("play")}${S.play === "paused" ? "" : word(playing ? "Playing" : "Play")}</button>` +
      `<button class="tb tb-pause${S.play === "paused" ? " on" : ""}" data-act="pause" title="Pause (F7)"${playing ? "" : " disabled"}>${ic("pause")}${S.play === "paused" ? word("Paused") : ""}</button>` +
      `<button class="tb tb-step" data-act="step" title="Step (F8)"${playing ? "" : " disabled"}>${ic("step-forward")}</button>` +
      `<button class="tb tb-stop" data-act="stop" title="Stop (Shift F5)"${playing ? "" : " disabled"}>${ic("square")}</button>` +
      `<div class="speeds">${["¼×", "½×", "1×", "2×"].map((speed) => `<button class="spd${S.speed === speed ? " on" : ""}" data-act="speed" data-v="${speed}">${speed}</button>`).join("")}</div>` +
      (playing ? `<span class="gt mono" title="The game's time">00:12.4</span>` : "") +
      `</div>`
    );
  };

  const tools = () =>
    [["select", "mouse-pointer-2", "Select"], ["move", "move-3d", "Move (W)"], ["rotate", "rotate-3d", "Turn (E)"], ["scale", "scale-3d", "Scale (R)"]]
      .map(([id, icon, title]) => `<button class="tl${S.tool === id ? " on" : ""}" data-act="tool" data-v="${id}" title="${title}">${ic(icon)}</button>`)
      .join("");

  // --- The page -------------------------------------------------------------------------------

  const render = () => {
    const stage = document.getElementById("stage");
    const frame = stage.querySelector(".frame");
    const classes = ["ed", "carbon", "t-" + S.theme, S.dens ? "c-" + S.dens : "", "is-" + S.play, S.stages ? "show-stages" : ""];
    document.body.classList.toggle("no-bar", S.bar === "0");
    const SCROLLED = ".tree, .insp, .as-grid, .log, .hist, .as-side, .scrolls";
    const scrolls = [...frame.querySelectorAll(SCROLLED)].map((el) => [el.className.split(" ")[0], el.scrollTop]);
    frame.innerHTML = `<div class="${classes.join(" ")}">${editor.render(S)}</div>`;
    for (const el of frame.querySelectorAll(SCROLLED)) {
      const kept = scrolls.findIndex(([name]) => name === el.className.split(" ")[0]);
      if (kept >= 0) el.scrollTop = scrolls.splice(kept, 1)[0][1];
    }
    editor.after(frame);
    layoutFrame();
    document.getElementById("ctl").innerHTML = controls();
    writeHash();
  };

  const layoutFrame = () => {
    const stage = document.getElementById("stage");
    const frame = stage.querySelector(".frame");
    const fixed = /^(\d+)x(\d+)$/.exec(S.size);
    stage.classList.toggle("fill", !fixed);
    stage.classList.toggle("scroll", Boolean(fixed) && S.zoom === "full");
    if (!fixed) {
      frame.style.cssText = "";
      return;
    }
    const width = Number(fixed[1]), height = Number(fixed[2]);
    const scale = S.zoom === "full" ? 1 : Math.min(stage.clientWidth / width, stage.clientHeight / height, 1);
    const left = Math.max(0, (stage.clientWidth - width * scale) / 2);
    const top = Math.max(0, (stage.clientHeight - height * scale) / 2);
    frame.style.cssText = `width:${width}px;height:${height}px;left:${left}px;top:${top}px;transform:scale(${scale})`;
  };

  const controls = () => {
    const seg = (key, items) => `<div class="seg">${items.map(([v, label]) => `<button class="${String(S[key]) === String(v) ? "on" : ""}" data-ctl="${key}" data-v="${v}">${label}</button>`).join("")}</div>`;
    return (
      editor.controls(seg) + `<span class="sp"></span>` +
      `<div class="grp"><span>Size</span>${seg("size", [["fill", "Window"], ["1280x800", "1280"], ["1920x1080", "1920"], ["2560x1440", "2560"]])}` +
      (S.size !== "fill" ? seg("zoom", [["fit", "Fit"], ["full", "100 %"]]) : "") + `</div>` +
      `<div class="grp">${seg("stages", [[false, "Stages off"], [true, "Stages"]])}</div>`
    );
  };

  const act = {
    select: (el, event) => {
      const id = el.dataset.id;
      if (event.ctrlKey || event.shiftKey) S.sel = S.sel.includes(id) ? S.sel.filter((other) => other !== id) : [...S.sel, id];
      else S.sel = [id];
      // A selection made elsewhere unfolds its row's parents.
      for (let p = D.byId[D.byId[id].parent]; p; p = D.byId[p.parent]) S.closed.delete(p.id);
    },
    clear: () => (S.sel = []),
    fold: (el) => (S.closed.has(el.dataset.id) ? S.closed.delete(el.dataset.id) : S.closed.add(el.dataset.id)),
    comp: (el) => (S.folded.has(el.dataset.key) ? S.folded.delete(el.dataset.key) : S.folded.add(el.dataset.key)),
    tool: (el) => (S.tool = el.dataset.v),
    speed: (el) => (S.speed = el.dataset.v),
    play: () => (S.play = "playing"),
    pause: () => (S.play = S.play === "paused" ? "playing" : "paused"),
    step: () => (S.play = "paused"),
    stop: () => (S.play = "stopped"),
  };

  const start = (given) => {
    editor = given;
    readHash();
    document.addEventListener("click", (event) => {
      const control = event.target.closest("[data-ctl]");
      if (control) {
        const key = control.dataset.ctl;
        S[key] = key === "stages" ? control.dataset.v === "true" : control.dataset.v;
        render();
        return;
      }
      const el = event.target.closest("[data-act]");
      // A click anywhere but in what is open over the areas closes it.
      const closes = S.over && S.over !== "toast" && !event.target.closest(".pop") && el?.dataset.act !== "over";
      if (closes) S.over = "";
      if (!el || el.disabled) return closes && render();
      (act[el.dataset.act] || editor.acts[el.dataset.act])?.(el, event);
      event.stopPropagation();
      render();
    });
    document.addEventListener("keydown", (event) => {
      if (!editor.key(event)) return;
      event.preventDefault();
      render();
    });
    window.addEventListener("resize", layoutFrame);
    window.addEventListener("hashchange", () => { readHash(); render(); });
    render();
  };

  return { S, D, start, draw: render, inScope, ic, stg, esc, thumb, selected, component, tree, inspector, log, hist, counts, viewport, place, menus, transport, tools };
})();
