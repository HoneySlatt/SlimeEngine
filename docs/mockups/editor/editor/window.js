// The editor's window: tiles on a ground, each holding tabs, and any tile shows any editor. A
// workspace is a named layout of tiles. The bar at the top holds the menus, the workspaces, Play, and
// what opens and closes tiles; the status line teaches the keys.

(() => {
  const K = window.KIT;
  const E = window.EDITORS, X = window.STATES;
  const { ic, stg, esc, D } = K;

  // A workspace: the tabs of each area. main is the large one, low0 and low1 stand under it, r0 and
  // r1 at the side.
  const WORKSPACES = {
    level: { label: "Level", icon: "map", stage: "", areas: { main: ["view"], r0: ["hierarchy"], r1: ["inspector"], low0: ["assets"], low1: ["console", "history"] } },
    material: { label: "Material", icon: "palette", stage: "9b", areas: { main: ["material"], r0: ["preview"], r1: ["inspector"], low0: ["view"], low1: ["assets", "console"] } },
    animation: { label: "Animation", icon: "person-standing", stage: "7", areas: { main: ["states"], r0: ["pose"], r1: ["inspector"], low0: ["animation"], low1: ["assets", "console"] } },
    sequence: { label: "Sequence", icon: "clapperboard", stage: "9b", areas: { main: ["view"], r0: ["hierarchy"], r1: ["inspector"], low0: ["sequencer"] } },
    profile: { label: "Profile", icon: "activity", stage: "7", areas: { main: ["profiler"], r0: ["frame"], low0: ["gpu"], low1: ["memory", "console"] } },
  };

  const GRAPH = [["Drag", "Link two ports"], ["Tab", "Add a node"], ["F", "Frame"], ["Middle Drag", "Pan"]];
  const TIME = [["Space", "Play"], ["K", "Set a key"], [", .", "Key before, after"], ["Wheel", "Zoom in time"]];
  const HINTS = { level: [["Click", "Select"], ["Alt Drag", "Orbit"], ["F", "Frame"], ["W E R", "Move, turn, scale"]], material: GRAPH, animation: [["Drag", "Link two states"], ...GRAPH.slice(1)], sequence: TIME, profile: [["Click", "Select a frame"], ["← →", "Frame before, after"], ["Wheel", "Zoom in time"]] };

  const areasOf = (S) => (S.areas[S.ws] ||= Object.fromEntries(Object.entries(WORKSPACES[S.ws].areas).map(([slot, tabs]) => [slot, { tabs: [...tabs], on: tabs[0] }])));

  // The first arrangement follows the window's width; after that, it is the person's. The agent's
  // column takes room, so the two others stand one over the other sooner.
  const width = (S) => (/^\d+/.test(S.size) ? parseInt(S.size, 10) : document.getElementById("stage").clientWidth);
  const layoutOf = (S) => (S.layout === "auto" ? (width(S) >= (S.agent === "1" ? 2200 : 1800) ? "columns" : "stack") : S.layout);

  // --- Tiles opened and closed -------------------------------------------------------------------------
  // A tile closed leaves its room to its neighbours and keeps its tabs for when it comes back.

  const closed = (S) => new Set(S.shut.split(",").filter(Boolean));
  const isShut = (S, slot) => closed(S).has(`${S.ws}:${slot}`);
  const shut = (S, slots, on) => {
    const all = closed(S);
    for (const slot of slots) on ? all.add(`${S.ws}:${slot}`) : all.delete(`${S.ws}:${slot}`);
    S.shut = [...all].join(",");
  };
  const present = (S) => Object.keys(areasOf(S));
  const shown = (S, slot) => present(S).includes(slot) && !isShut(S, slot);
  const SIDES = { low: ["low0", "low1"], right: ["r0", "r1"], left: ["r0"], main: ["main"] };
  // The sides that the layout has: with one column at each side, the hierarchy is the left one.
  const sidesOf = (S) => (kindOf(S) === "sides" ? [["left", ["r0"]], ["low", SIDES.low], ["right", ["r1"]]] : [["low", SIDES.low], ["right", SIDES.right]]);
  const kindOf = (S) => (S.ws === "level" || S.ws === "sequence" ? layoutOf(S) : "stack");
  // In a narrow window the agent is a tab beside the inspector; in a wide one, a column of its own.
  const agentAsTab = (S) => width(S) < 1500;

  // The tile that has the keys: the one pressed last, the view before any press.
  const keysAt = (S) => (S.at && shown(S, S.at) ? S.at : S.agent === "1" && S.at === "a0" ? "a0" : present(S).find((slot) => shown(S, slot)));

  // --- An area ---------------------------------------------------------------------------------------

  const area = (S, slot, cls = "") => {
    const a = areasOf(S)[slot];
    if (!a) return "";
    const e0 = E[a.on];
    const tabs = a.tabs.map((id) => {
      const e = E[id], on = id === a.on;
      const badge = on ? 0 : e.badge?.(); // the tile shown counts by itself
      return `<button class="ft${on ? " on" : ""}" role="tab" data-act="tab" data-slot="${slot}" data-v="${id}">${ic(e.icon)}<span class="fl-n">${e.label()}</span>${e.dirty && S.sit !== "loading" ? `<i class="unsaved" title="Not written"></i>` : ""}${badge ? `<span class="cnt">${badge}</span>` : ""}${on && a.tabs.length > 1 ? `<span class="cx" data-act="closeTab" data-slot="${slot}" data-v="${id}" title="Close">${ic("x")}</span>` : ""}</button>`;
    }).join("");
    const choosing = S.over === "choose:" + slot;
    return `<section class="area ${cls} s-${slot} e-${a.on}${keysAt(S) === slot ? " has-keys" : ""}" data-slot="${slot}">
      <header class="ah"><div class="fts" role="tablist">${tabs}</div><button class="ib more${choosing ? " on" : ""}" data-act="over" data-v="choose:${slot}" title="Another editor here, or this tile alone">${ic("chevron-down")}</button>${choosing ? chooser(S, slot) : ""}
        ${e0.head(S)}${S.max === slot ? `<button class="bt back" data-act="alone" data-v="${slot}" title="Every tile again (Ctrl Shift Enter)">${ic("minimize-2")}Every tile</button>` : `<button class="ib shut" data-act="tile" data-v="${slot}" title="Close this tile">${ic("x")}</button>`}</header>
      <div class="ab">${(S.sit === "loading" && X.loading[a.on]?.()) || e0.body(S)}</div></section>`;
  };

  const GROUPS = [
    ["Level", ["view", "hierarchy", "inspector", "assets", "history", "console", "agent"]],
    ["Look", ["material", "preview", "look", "lights", "particles", "tiles"]],
    ["Motion and sound", ["animation", "pose", "states", "sequencer", "mixer"]],
    ["Play", ["scripts", "input", "physics", "ai", "navmesh", "story", "tables", "rewind"]],
    ["Measure and ship", ["profiler", "gpu", "memory", "quality", "build"]],
  ];
  const chooser = (S, slot) => {
    const open = Object.values(areasOf(S)).flatMap((a) => a.tabs);
    const item = (id) => `<button class="mi${areasOf(S)[slot].on === id ? " cur" : ""}" data-act="put" data-slot="${slot}" data-v="${id}">${ic(E[id].icon)}<span class="ell">${E[id].name}</span>${open.includes(id) ? `<i class="opn" title="Open"></i>` : ""}${stg(E[id].stage === "6c" ? "" : E[id].stage)}</button>`;
    return `<div class="pop choose">${GROUPS.map(([name, ids]) => [name, ids.filter((id) => K.inScope(E[id].stage))]).filter(([, ids]) => ids.length).map(([name, ids]) => `<div class="cg"><h5>${name}</h5>${ids.map(item).join("")}</div>`).join("")}
      <footer>${[["alone", slot, "maximize-2", S.max === slot ? "Every tile" : "This tile alone", "Ctrl Shift Enter"], ["over", "", "columns-2", "Split", ""], ["over", "", "picture-in-picture-2", "Float", ""]].map(([act, v, icon, name, keys]) => `<button class="mi" data-act="${act}" data-v="${v}">${ic(icon)}<span>${name}</span>${keys ? `<kbd>${keys}</kbd>` : ""}</button>`).join("")}</footer></div>`;
  };

  // --- What opens over the areas ----------------------------------------------------------------------

  const COMMANDS = [
    ["Write the level", "file.save", "Ctrl S", "save"], ["Create an entity", "edit.create", "Ctrl Shift N", "plus"], ["Duplicate", "edit.duplicate", "Ctrl D", "copy"],
    ["Group", "edit.group", "Ctrl G", "group"], ["Place a prefab…", "edit.place", "", "package"], ["Frame the selection", "view.frame", "F", "focus"],
    ["Two views", "view.two_viewports", "", "columns-3"], ["Reset the layout", "view.reset_layout", "", "panels-top-left"], ["Play", "play.start", "F5", "play"],
  ];
  const results = (S) => {
    const q = (S.q ?? "").trim().toLowerCase(), has = (text) => !q || text.toLowerCase().includes(q);
    const row = (act, v, icon, name, note, right) => `<button class="pr" data-act="${act}" data-v="${v}" data-id="${v}">${ic(icon)}<span class="ell">${esc(name)}</span><span class="pn ell">${esc(note)}</span>${right ? `<kbd>${right}</kbd>` : ""}</button>`;
    const groups = [
      ["Entities", q ? D.entities.filter((e) => K.inScope(e.stage) && has(e.identity)).slice(0, 6).map((e) => row("go", e.id, D.KINDS[e.kind].icon, e.name, e.identity)) : []],
      ["Assets", q ? D.ASSETS.filter((a) => has(a[0])).slice(0, 4).map((a) => row("over", "", { mesh: "box", prefab: "package", material: "palette", texture: "image" }[a[1]], a[0], a[1])) : []],
      ["Commands", COMMANDS.filter((c) => has(c[0]) || has(c[1])).slice(0, 7).map((c) => row(c[1] === "play.start" ? "play" : "over", "", c[3], c[0], c[1], c[2]))],
      ["Editors", Object.entries(E).filter(([, e]) => K.inScope(e.stage) && has(e.name)).slice(0, q ? 5 : 4).map(([id, e]) => row("open", id, e.icon, e.name, "show it"))],
    ].filter(([, rows]) => rows.length);
    return groups.map(([name, rows]) => `<h5>${name}</h5>${rows.join("")}`).join("") || `<div class="void small">${ic("search")}<span>Nothing has this name.</span></div>`;
  };
  const palette = (S) => `<div class="pop palette"><label class="pq">${ic("search")}<input id="pq" value="${esc(S.q ?? "")}" placeholder="An entity, an asset, a command, an editor" spellcheck="false" autocomplete="off"></label><div class="found scrolls">${results(S)}</div><footer><span><kbd>Enter</kbd>Run</span><span><kbd>Esc</kbd>Close</span></footer></div>`;

  // uwui draws this mark and answers for it (ADR-0336); the editor only keeps a place for it, and what
  // the agent did is in the history, step by step.
  const mark = (S) => {
    if (S.sit === "several") {
      const one = ([name, level]) => `<div class="mk-r">${ic("bot")}<b class="ell">${name}</b><div class="pill">${["Look", "Act"].map((l) => `<button class="tx${l === level ? " on" : ""}">${l}</button>`).join("")}</div><button class="bt ghost" data-act="detach">Detach</button></div>`;
      return `<div class="mark" role="status"><button class="mk-b${S.over === "mark" ? " on" : ""}" data-act="over" data-v="mark">${ic("bot")}<span>3 agents</span></button>${S.over === "mark" ? `<div class="pop mk-p"><b>3 agents are attached</b>${[["Claude Code", "Act"], ["Codex", "Look"], ["DeepSeek", "Look"]].map(one).join("")}</div>` : ""}</div>`;
    }
    // The agent of the tile has the mark too, whether its tile shows or not.
    const outside = S.sit === "attached" || S.sit === "asked", spoken = !outside && window.AGENT.spoken();
    if (!outside && !spoken) return "";
    const act = outside ? S.level === "act" : S.how === "act", asked = S.sit === "asked", name = spoken || "Claude Code";
    return `<div class="mark" role="status"><button class="mk-b${S.over === "mark" ? " on" : ""}" data-act="over" data-v="mark" title="An agent drives the editor: who it is, what it may do, how to stop it">${ic("bot")}<span>${name}</span><span class="mk-l${asked ? " asks" : ""}">${asked ? "asks to act" : act ? "acts" : "looks"}</span></button>${S.over === "mark" ? `<div class="pop mk-p"><b>${name} is attached</b><p>${outside ? "It works from outside, in a terminal or another application." : "You talk with it in the agent's tile."}</p>
      <h5>It may</h5>${X.levels(act ? "act" : "look", outside ? "level" : "how")}
      <div class="mk-f"><button class="bt" data-act="detach">Detach</button>${outside ? `<button class="bt ghost" data-act="detach">Forget this agent</button>` : ""}</div></div>` : ""}</div>`;
  };

  // The window drawn small: each tile a button that closes it or brings it back.
  const map = (S) => {
    const areas = areasOf(S), kind = kindOf(S);
    const cell = (slot, cls = "") => (areas[slot] ? `<button class="mp ${cls}${isShut(S, slot) ? "" : " on"}" aria-pressed="${!isShut(S, slot)}" data-act="tile" data-keep="1" data-v="${slot}">${ic(E[areas[slot].on].icon)}<span class="ell">${E[areas[slot].on].label()}</span></button>` : "");
    const right = kind === "stack" ? `<div class="mc r">${cell("r0")}${cell("r1")}</div>` : kind === "sides" ? `<div class="mc r">${cell("r1")}</div>` : `<div class="mc r">${cell("r0")}</div><div class="mc r">${cell("r1")}</div>`;
    return `<div class="pop map"><h5>Tiles</h5><div class="mm">${kind === "sides" ? `<div class="mc r">${cell("r0")}</div>` : ""}<div class="mc c">${cell("main", "big")}<div class="ml">${cell("low0")}${cell("low1")}</div></div>${right}<div class="mc r"><button class="mp${S.agent === "1" ? " on" : ""}" aria-pressed="${S.agent === "1"}" data-act="agent" data-keep="1">${ic("bot")}<span>Agent</span></button></div></div>
      <footer>${[["columns", "Two columns"], ["stack", "Stacked"], ["sides", "Both sides"]].map(([id, name]) => `<button class="mi${kindOf(S) === id ? " cur" : ""}" data-act="arrange" data-v="${id}"><span>${name}</span></button>`).join("")}<span class="sp"></span><button class="mi" data-act="reset"><span>Reset</span></button></footer></div>`;
  };

  // --- The window ---------------------------------------------------------------------------------------

  const render = (S) => {
    if (S.scope === "6c") { S.ws = "level"; S.agent = "0"; }
    if (S.sheet === "1") return `<div></div>${X.sheet()}<div></div>`;
    const areas = areasOf(S), kind = kindOf(S);
    const agentTab = S.agent === "1" && agentAsTab(S);
    // The tile of the agent goes where the window has room for it.
    for (const a of Object.values(areas)) if (a.tabs.includes("agent")) { a.tabs = a.tabs.filter((t) => t !== "agent"); if (a.on === "agent") { a.on = a.tabs[0]; a.was = "agent"; } }
    if (agentTab) { const a = areas.r1 || areas.r0; a.tabs = [...a.tabs, "agent"]; if (a.was === "agent" || S.fresh) a.on = "agent"; }
    delete areas.a0;
    if (S.agent === "1" && !agentTab) areas.a0 = { tabs: ["agent"], on: "agent" };
    for (const a of Object.values(areas)) delete a.was;
    S.fresh = false;
    const spaces = Object.entries(WORKSPACES).filter(([, w]) => !w.stage || K.inScope(w.stage));
    const open = (slots) => slots.filter((slot) => shown(S, slot));
    const low = open(SIDES.low), main = shown(S, "main");
    const split = (dir, name) => `<div class="split ${dir}" data-split="${name}"></div>`;
    const lows = low.length ? `<div class="low n${low.length}${main ? "" : " fill"}" data-unit="low">${low.map((slot) => area(S, slot)).join("")}</div>` : "";
    const centre = main || low.length ? `<div class="centre">${main ? area(S, "main", "grow") : ""}${main && low.length ? split("h", "lh") : ""}${lows}</div>` : "";
    // A column, with the border that a drag moves on the side of the view.
    const column = (name, slots, border, before = false) => {
      const list = open(slots);
      if (!list.length) return "";
      const col = `<div class="col ${name}${centre ? "" : " fill"}" data-unit="${name}">${list.map((slot, n) => (n ? split("h", "r0") : "") + area(S, slot, list.length === 1 || n ? "grow" : "upper")).join("")}</div>`;
      return before ? col + split("v", border) : split("v", border) + col;
    };
    const grid = S.sit === "start" ? X.start() : S.max && areas[S.max]
      ? area(S, S.max, "grow")
      : (kind === "sides" ? `${column("tree-c", ["r0"], "tw", true)}${centre}${column("insp-c", ["r1"], "rw")}`
      : kind === "columns" ? `${centre}${column("tree-c", ["r0"], "tw2")}${column("insp-c", ["r1"], "rw")}`
      : `${centre}${column("insp-c", ["r0", "r1"], "rw")}`) + column("agent-c", ["a0"], "aw");
    const sizes = Object.entries(S.sz).map(([name, value]) => `--${name}:${value}px`).join(";");
    // Without a level there is nothing to play, and no tile to arrange.
    const none = S.sit === "start", idle = none || S.sit === "loading";
    const hint = (keys, what) => `<span class="hint"><kbd>${keys}</kbd>${what}</span>`;

    return `
<header class="top">
  <div class="tl-l">
    <button class="lg-b" title="SlimeEngine"><span class="logo"></span></button>
    <nav class="menus">${K.menus()}</nav><button class="ib burger" title="File, Edit, View, Play, Help">${ic("menu")}</button>
    ${spaces.length > 1 && !none ? `<nav class="spaces">${spaces.map(([id, w]) => `<button class="ws${S.ws === id ? " on" : ""}" data-act="workspace" data-v="${id}">${ic(w.icon)}<span>${w.label}</span>${stg(w.stage)}</button>`).join("")}<button class="ib" title="Keep this layout under a name">${ic("plus")}</button>${stg("7")}</nav>` : ""}
  </div>
  ${idle ? K.transport().replace(`data-act="play"`, `data-act="play" disabled`) : K.transport()}
  <div class="tl-r">
    ${mark(S)}
    <button class="ib big" data-act="over" data-v="palette" title="Search, or run a command (Ctrl K)">${ic("search")}</button>
    ${none ? "" : `<div class="sides">${sidesOf(S).map(([id, slots]) => { const some = open(slots).length > 0; return `<button class="ib${some ? " in" : ""}" data-act="side" data-v="${id}" aria-pressed="${some}" title="${some ? "Close" : "Open"} ${{ low: "the foot (Ctrl J)", right: "the right side (Ctrl B)", left: "the left side" }[id]}">${ic({ low: "panel-bottom", right: "panel-right", left: "panel-left" }[id])}</button>`; }).join("")}<button class="ib${S.over === "map" ? " on" : ""}" data-act="over" data-v="map" title="Every tile of the window">${ic("layout-dashboard")}</button></div>`}
    ${K.inScope("7") ? `<button class="ag-b${S.agent === "1" ? " in" : ""}" data-act="agent" aria-pressed="${S.agent === "1"}" title="Talk to an agent (Ctrl L)">${ic("message-square")}</button>${stg("7")}` : ""}
    ${S.win === "1" ? `<div class="win"><button>${ic("minus")}</button><button>${ic("square")}</button><button>${ic("x")}</button></div>` : ""}
  </div>
</header>
<div class="grid k-${S.max ? "max" : kind} w-${S.ws}" style="${sizes}">${grid}</div>
<footer class="status">
  ${(none ? [["↑ ↓", "Choose"], ["Enter", "Open"], ["Ctrl K", "Search"]] : HINTS[S.ws]).map(([keys, what]) => hint(keys, what)).join("")}
  <span class="sp"></span>
  ${none ? `<span class="st">No level open</span>` : S.sit === "loading" ? `<span class="st">Opening yard</span>` : `<span class="st"><i class="unsaved"></i>3 steps not written</span>${S.sel.length > 1 ? `<span class="st">${S.sel.length} selected</span>` : ""}${K.counts().error ? `<span class="st bad">${ic("circle-alert")}1 not cooked</span>` : `<span class="st">${ic("check")}Cooked</span>`}<span class="st mono">240 Hz</span>`}
</footer>
${S.over === "palette" ? palette(S) : ""}${S.over === "map" ? map(S) : ""}${S.sit === "consent" ? X.consent() : ""}`;
  };

  // --- What a click does ----------------------------------------------------------------------------------

  // Shows an editor in an area. One that is open elsewhere changes places with the one shown here, so
  // that choosing again undoes it: a layout holds each editor once.
  const put = (S, slot, id) => {
    const areas = areasOf(S), here = areas[slot];
    if (!here.tabs.includes(id)) {
      const from = Object.values(areas).find((a) => a.tabs.includes(id)), left = here.on;
      if (from) {
        from.tabs = from.tabs.map((t) => (t === id ? left : t));
        if (from.on === id) from.on = left;
        here.tabs = here.tabs.map((t) => (t === left ? id : t));
      } else here.tabs = [...here.tabs, id];
    }
    here.on = id;
  };
  const S = K.S;
  const side = (id) => {
    const slots = (sidesOf(S).find(([name]) => name === id)?.[1] || SIDES.low).filter((slot) => present(S).includes(slot));
    const close = slots.some((slot) => shown(S, slot));
    if (close && present(S).filter((slot) => shown(S, slot) && !slots.includes(slot)).length < 1) return;
    // A side comes back as it was: a tile closed on its own stays closed.
    const kept = (S.kept ||= {}), name = `${S.ws}:${id}`;
    if (close) kept[name] = slots.filter((slot) => shown(S, slot));
    shut(S, close ? slots : kept[name] || slots, close);
    S.max = "";
  };
  const acts = {
    tab: (el) => (areasOf(S)[el.dataset.slot].on = el.dataset.v),
    closeTab: (el) => {
      const a = areasOf(S)[el.dataset.slot];
      a.tabs = a.tabs.filter((t) => t !== el.dataset.v);
      a.on = a.tabs[0];
    },
    put: (el) => { put(S, el.dataset.slot, el.dataset.v); S.over = ""; },
    tile: (el) => {
      const slot = el.dataset.v, close = !isShut(S, slot);
      if (slot === "a0") { S.agent = "0"; return; }
      // The last tile stays: a window of nothing helps nobody.
      if (close && present(S).filter((other) => shown(S, other)).length < 2) return;
      shut(S, [slot], close);
      if (S.max === slot) S.max = "";
    },
    side: (el) => side(el.dataset.v),
    agent: () => { S.at = "a0"; S.agent = S.agent === "1" ? "0" : "1"; S.fresh = S.agent === "1"; S.max = ""; },
    arrange: (el) => { S.layout = el.dataset.v; },
    reset: () => { delete S.areas[S.ws]; shut(S, ["main", "low0", "low1", "r0", "r1"], false); S.layout = "auto"; S.sz = {}; S.over = ""; },
    ...window.AGENT.acts,
    workspace: (el) => { S.ws = el.dataset.v; S.max = ""; },
    alone: (el) => { S.max = S.max === el.dataset.v ? "" : el.dataset.v; S.over = ""; },
    mode: (el) => { S.mode = el.dataset.v; S.over = ""; },
    situation: (el) => { S.sit = el.dataset.v; },
    level: (el) => { S.level = el.dataset.v; if (S.sit === "asked") S.sit = "attached"; },
    detach: () => { if (S.sit) S.sit = ""; else { S.talked = false; S.agent = "0"; } S.over = ""; },
    values: (el) => (S.vals = el.dataset.v),
    material: (el) => { if (K.inScope("9b")) { S.ws = "material"; S.max = ""; } },
    go: (el) => { S.sel = [el.dataset.id]; S.over = ""; for (let p = D.byId[D.byId[el.dataset.id].parent]; p; p = D.byId[p.parent]) S.closed.delete(p.id); },
    find: (el) => { S.find = S.find === el.dataset.v ? "" : el.dataset.v; },
    over: (el) => { S.over = S.over === el.dataset.v ? "" : el.dataset.v; S.q = ""; },
    open: (el) => {
      const id = el.dataset.v, slot = Object.entries(areasOf(S)).find(([, a]) => a.tabs.includes(id))?.[0];
      if (id === "agent") { S.agent = "1"; S.fresh = true; S.over = ""; return; }
      const to = slot || (areasOf(S).low1 ? "low1" : "low0");
      put(S, to, id);
      shut(S, [to], false);
      S.over = ""; S.max = "";
    },
  };

  const key = (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") { S.over = S.over === "palette" ? "" : "palette"; S.q = ""; return true; }
    const at = { j: "low", b: "right" }[event.key.toLowerCase()];
    if (event.ctrlKey && at) { side(at); return true; }
    const seek = areasOf(S)[keysAt(S)]?.on;
    if (event.ctrlKey && event.key.toLowerCase() === "f" && ["hierarchy", "inspector"].includes(seek)) { S.find = seek; return true; }
    if (event.ctrlKey && event.key.toLowerCase() === "l") { acts.agent(); return true; }
    if (event.ctrlKey && event.shiftKey && event.key === "Enter") { S.max = S.max ? "" : keysAt(S); return true; }
    if (event.key === "Escape") { if (S.over) S.over = ""; else if (S.mode && S.mode !== "place") S.mode = ""; else if (S.find) S.find = ""; else if (S.max) S.max = ""; else return false; return true; }
    if (event.target.matches("textarea")) return false;
    if (event.target.matches("input")) {
      if (event.key === "Enter") { document.querySelector(".palette .pr")?.click(); return false; }
      return false;
    }
    if (event.ctrlKey || event.altKey || event.metaKey) return false;
    // Play's keys are the editor's own (editor.keys.kdl).
    if (event.key === "F5") { S.play = event.shiftKey ? "stopped" : "playing"; return true; }
    if (event.key === "F7" && S.play !== "stopped") { S.play = S.play === "paused" ? "playing" : "paused"; return true; }
    if (event.key === "F8" && S.play !== "stopped") { S.play = "paused"; return true; }
    const tool = { w: "move", e: "rotate", r: "scale" }[event.key];
    if (tool) { S.tool = tool; return true; }
    return false;
  };

  // A side that opens grows to its size, one that closes shrinks to nothing, and the view follows.
  // What stands in for a side that closes is an empty tile.
  let was = null;
  const slide = (frame) => {
    const units = new Map([...frame.querySelectorAll("[data-unit]")].map((el) => [el.dataset.unit, el]));
    const now = { ws: S.ws, max: S.max, kind: kindOf(S), size: S.size, sizes: new Map([...units].map(([id, el]) => [id, id === "low" ? el.offsetHeight : el.offsetWidth])) };
    const before = was;
    was = now;
    if (!before || before.ws !== now.ws || before.max !== now.max || before.size !== now.size || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const time = { duration: parseFloat(getComputedStyle(frame.querySelector(".carbon")).getPropertyValue("--d-tile")), easing: "cubic-bezier(0.2, 0, 0, 1)" };
    for (const [id, el] of units) {
      if (before.sizes.has(id) || el.classList.contains("fill")) continue;
      const side = id === "low" ? "height" : "width";
      el.animate([{ [side]: "0px", opacity: 0 }, { [side]: now.sizes.get(id) + "px", opacity: 1 }], time);
    }
    if (before.kind !== now.kind) return;
    for (const [id, size] of before.sizes) {
      if (units.has(id)) continue;
      const side = id === "low" ? "height" : "width", ghost = document.createElement("div");
      ghost.className = "ghost";
      ghost.style[side] = size + "px";
      const grid = frame.querySelector(".grid"), centre = grid.querySelector(".centre");
      if (id === "low") centre?.append(ghost);
      else if (id === "tree-c" && now.kind === "sides") grid.prepend(ghost);
      else grid.insertBefore(ghost, id === "agent-c" ? null : id === "insp-c" ? units.get("agent-c")?.previousSibling ?? null : units.get("insp-c")?.previousSibling ?? null);
      ghost.animate([{ [side]: size + "px", opacity: 1 }, { [side]: "0px", opacity: 0 }], time).onfinish = () => ghost.remove();
    }
  };

  // After a render: the palette's field, and the borders that can be dragged.
  const after = (frame) => {
    if (S.sheet === "1") return X.force();
    window.AGENT.after(frame);
    slide(frame);
    const input = frame.querySelector("#pq");
    if (input) {
      input.focus();
      input.setSelectionRange(input.value.length, input.value.length);
      input.addEventListener("input", () => { S.q = input.value; frame.querySelector(".found").innerHTML = results(S); });
    }
    if (S.find && S.found !== S.find) frame.querySelector(".fin")?.focus();
    S.found = S.find;
    // A press in a tile gives it the keys.
    for (const el of frame.querySelectorAll(".area")) el.addEventListener("pointerdown", () => { S.at = el.dataset.slot; for (const other of frame.querySelectorAll(".area")) other.classList.toggle("has-keys", other === el); });
    const grid = frame.querySelector(".grid");
    // The tree shows its selected row, whatever its area's height.
    const row = frame.querySelector(".tree .row.sel"), tree = row?.closest(".tree");
    if (row && S.shown !== S.sel[0]) {
      const up = row.offsetTop - tree.offsetTop;
      if (up < tree.scrollTop || up + row.offsetHeight > tree.scrollTop + tree.clientHeight) tree.scrollTop = up - tree.clientHeight / 2;
      S.shown = S.sel[0];
    }
    for (const bar of frame.querySelectorAll("[data-split]")) {
      bar.addEventListener("pointerdown", (down) => {
        down.preventDefault();
        const name = bar.dataset.split, scale = frame.getBoundingClientRect().width / frame.offsetWidth;
        const target = { lh: ".low", rw: ".insp-c", tw: ".tree-c", tw2: ".tree-c", aw: ".agent-c", r0: ".upper" }[name];
        const box = frame.querySelector(`.grid ${target}`).getBoundingClientRect();
        const upright = name === "lh" || name === "r0";
        const start = (upright ? box.height : box.width) / scale, from = upright ? down.clientY : down.clientX;
        const sign = name === "tw" || name === "r0" ? 1 : -1, variable = name === "tw2" ? "tw" : name;
        // Dragged almost to nothing, the tiles behind the border close.
        const box0 = frame.querySelector(`.grid ${target}`), slots = [...box0.querySelectorAll(".area"), ...(box0.matches(".area") ? [box0] : [])].map((el) => el.dataset.slot);
        let little = false;
        const move = (event) => {
          const wanted = start + (sign * ((upright ? event.clientY : event.clientX) - from)) / scale, size = Math.round(Math.max(120, wanted));
          little = wanted < 70;
          box0.classList.toggle("going", little);
          grid.style.setProperty("--" + variable, size + "px");
          if (!little) S.sz[variable] = size;
        };
        const up = () => {
          window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up);
          if (!little) return;
          delete S.sz[variable];
          if (slots[0] === "a0") S.agent = "0"; else shut(S, slots, true);
          K.draw();
        };
        window.addEventListener("pointermove", move);
        window.addEventListener("pointerup", up);
      });
    }
  };

  window.EDITOR = {
    render, acts, key, after,
    controls: (seg) =>
      `<div class="grp"><span>Theme</span>${seg("theme", [["dark", "Dark"], ["light", "Light"], ["contrast", "Contrast"]])}</div>` +
      `<div class="grp"><span>Density</span>${seg("dens", [["", "Balanced"], ["compact", "Compact"]])}</div>` +
      `<div class="grp"><span>Show</span>${seg("sit", [["", "A level"], ["start", "No level"], ["loading", "Opening"], ["recover", "Recovered"], ["changed", "Changed outside"], ["consent", "An agent asks"], ["attached", "It is attached"], ["asked", "It asks to act"], ["several", "Several"]])}${seg("sheet", [["0", "Window"], ["1", "Every state"]])}</div>` +
      `<div class="grp"><span>Agent</span>${seg("agent", [["0", "Closed"], ["1", "Open"]])}${S.agent === "1" ? seg("talk", [["", "Talking"], ["first", "First time"], ["working", "It works"], ["asking", "It asks"], ["signin", "Not signed in"], ["limit", "Limit"], ["lost", "Stopped"]]) : ""}</div>` +
      `<div class="grp"><span>Layout</span>${seg("layout", [["auto", "By width"], ["columns", "Two columns"], ["stack", "Stacked"], ["sides", "Both sides"]])}</div>` +
      `<div class="grp"><span>Editor</span>${seg("scope", [["full", "Stage 9b"], ["6c", "Stage 6c"]])}</div>` +
      `<div class="grp"><span>Window</span>${seg("win", [["0", "Niri"], ["1", "Windows, GNOME"]])}</div>`,
  };
})();
