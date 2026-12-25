// The editor when all is not well, or not yet: no level open, a level that opens, steps recovered,
// an asset that is missing, an agent that asks to drive the editor. Then the sheet that shows every
// part in each of its states, for whoever builds them.

window.STATES = (() => {
  const K = window.KIT;
  const { ic, stg, esc, D } = K;
  const S = K.S;

  // --- What is empty, waits or went wrong: one shape for all -------------------------------------------
  // An icon, what is, then what to do about it. The words say it, the colour only helps.

  const note = (icon, title, text, buttons = "", cls = "") => `<div class="note ${cls}">${ic(icon)}<b>${title}</b>${text ? `<span>${text}</span>` : ""}${buttons ? `<div class="note-b">${buttons}</div>` : ""}</div>`;
  const bt = (name, cls = "", extra = "") => `<button class="bt ${cls}"${extra}>${name}</button>`;
  const bar = (share, text) => `<div class="prog" role="progressbar" aria-valuenow="${share}" aria-valuemin="0" aria-valuemax="100"><i style="width:${share}%"></i></div>${text ? `<span class="wait-t">${text}</span>` : ""}`;

  // --- The window without a level --------------------------------------------------------------------------

  const RECENT = [["yard", "examples/assets", "today, 11:40", 1], ["garden", "examples/assets", "yesterday", 0], ["lamps", "examples/assets/tests", "18 December", 2]];
  const start = () => `<section class="area grow start">
    <div class="st-in"><span class="logo"></span><h1>Open a level</h1>
      <div class="st-l">${RECENT.map(([name, folder, when, n], i) => `<button class="st-r" data-act="situation" data-v=""><span class="st-v" style="--n:${n}"></span><span class="st-n"><b>${name}</b><small>${folder}</small></span><span class="st-w">${when}</span>${i ? "" : `<kbd>Enter</kbd>`}</button>`).join("")}</div>
      <div class="st-b">${bt(`${ic("folder-open")}Choose a file`, "", ` title="Ctrl O"`)}${bt(`${ic("file-plus")}New level`, "", "")}${stg("idea")}</div></div></section>`;

  // --- A level that opens ---------------------------------------------------------------------------------------
  // The window keeps its tiles, so that nothing jumps once the level is there.

  const bones = (n) => `<div class="bones" aria-hidden="true">${Array.from({ length: n }, (_, i) => `<i style="--w:${[58, 74, 46, 66, 82, 52, 70][i % 7]}%;--d:${[0, 1, 2, 2, 1, 2, 1][i % 7]}"></i>`).join("")}</div>`;
  const loading = {
    view: () => `<div class="vp-wait"><b>Opening yard</b>${bar(56, "214 of 380 assets read")}${bt("Cancel", "ghost", ` data-act="situation" data-v=""`)}</div>`,
    hierarchy: () => bones(14),
    inspector: () => note("mouse-pointer-2", "", "Select an entity to see its components."),
  };

  // --- What stands over the view -----------------------------------------------------------------------------------

  const banner = (icon, cls, text, buttons) => `<div class="banner ${cls}" role="status">${ic(icon)}<span>${text}</span><span class="sp"></span>${buttons}</div>`;
  const recovered = () => banner("history", "", "<b>3 steps recovered.</b> The editor stopped at 11:38 before they were written.", `${bt("See them", "ghost", ` data-act="open" data-v="history"`)}${bt("Write the level", "main", ` data-act="situation" data-v=""`)}`);

  // A program other than the editor wrote a file of the level that is open: an agent by its own tools, a
  // change of branch. Neither version is lost: the one not taken is set aside beside the file.
  const changed = () => banner("file-pen", "", "<b>lights.scene was changed outside the editor</b>, where 1 of your steps is not written.", `${bt("Take the file's", "ghost", ` data-act="situation" data-v="" title="Your step is set aside"`)}${bt("Keep mine", "", ` data-act="situation" data-v="" title="The file's version is set aside"`)}`);

  // --- The prompt about an agent from outside --------------------------------------------------------------------------
  // uwui draws it above every program (consent.rs) and keeps its rules: the agent says its own name, so
  // the program that connected, which the system names, stands first; Refuse is the first button; no
  // button holds the focus or is made to stand out, and none answers in the first half second. Its
  // drawing here is asked of uwui, whose own has one size of text and no order. An agent that the
  // person starts from the agent's tile needs no such prompt: they chose it.

  // What an agent may do, the same two levels wherever they are chosen (ADR-0360): in the prompt, in the
  // mark, in the agent's tile. *Look* is chosen beforehand.
  const LEVELS = [
    ["look", "Look", "It reads all that the editor shows, and proposes. The level changes when you keep it.", "eye"],
    ["act", "Act", "It does what you could do in this window. Each change is a step of the history.", "zap"],
  ];
  const levels = (on, act) => `<div class="lv2" role="radiogroup">${LEVELS.map(([id, name, note, icon]) => `<button class="opt${id === on ? " cur" : ""}" role="radio" aria-checked="${id === on}" data-act="${act}" data-v="${id}">${ic(icon)}<span><b>${name}</b><small>${note}</small></span>${id === on ? ic("check", "ok") : ""}</button>`).join("")}</div>`;

  const consent = () => {
    const fact = (icon, name, text, cls = "") => `<div class="uw-f ${cls}">${ic(icon)}<div><b>${name}</b><span>${text}</span></div></div>`;
    const button = (name, cls = "") => `<button class="${cls}" data-act="situation" data-v="${name === "Refuse" ? "" : "attached"}">${name}</button>`;
    return `<div class="uw-back"><div class="uw" role="dialog" aria-labelledby="uw-t">
      <header><span class="uw-i">${ic("bot")}</span><div><h2 id="uw-t">An agent wants to drive the editor</h2><p>Allow it only if you started it.</p></div></header>
      <div class="uw-l">${fact("square-terminal", "claude", `<span class="mono">/nix/store/…claude-code/bin/claude</span>`)}${fact("tag", "Calls itself “Claude Code 3.1”", "Through slime-mcp 0.9. This name is not checked.", "said")}</div>
      <h5>It may</h5>${levels(S.level === "act" ? "act" : "look", "level")}
      <div class="uw-b">${button("Refuse")}${button("Allow this time")}</div>${button("Always allow this agent", "uw-a")}</div></div>`;
  };

  // --- The sheet ----------------------------------------------------------------------------------------------------------
  // The states are the look's own rules: each rule for :hover, :active and :focus-visible is copied
  // under a class, so that the sheet shows what the pointer would.

  const force = () => {
    if (document.getElementById("forced")) return;
    const rules = [];
    for (const sheet of document.styleSheets) {
      if (!/\/look\/|kit\.css/.test(sheet.href || "")) continue;
      for (const rule of sheet.cssRules) {
        if (!rule.selectorText || !/:(hover|active|focus-visible)/.test(rule.selectorText)) continue;
        const text = rule.cssText.replace(/:hover/g, ".s-hover").replace(/:active/g, ".s-press").replace(/:focus-visible/g, ".s-focus");
        rules.push(text);
      }
    }
    const style = document.createElement("style");
    style.id = "forced";
    style.textContent = rules.join("\n");
    document.head.append(style);
  };

  const COLS = ["At rest", "Under the pointer", "Pressed", "Keyboard focus", "Chosen", "Off"];
  // A part drawn with a class added to its first element.
  const on = (html, cls) => html.replace(/class="/, `class="${cls} `);
  const row = (name, html, { chosen = "", off = "" } = {}) => `<div class="sh-r"><span class="sh-n">${name}</span>${[html, on(html, "s-hover"), on(html, "s-hover s-press"), on(html, "s-focus"), chosen, off].map((h) => `<div class="sh-c">${h}</div>`).join("")}</div>`;
  const num = (v, unit = "m", cls = "") => `<span class="num ${cls}"><span class="nv">${v}</span><span class="un">${unit}</span></span>`;
  const range = (v, p, cls = "") => `<span class="num range ${cls}" style="--p:${p}%"><span class="fill"></span><span class="nv">${v}</span></span>`;
  const f = (label, inner, cls = "", after = "") => `<div class="f ${cls}"><label>${label}</label><div class="v">${inner}</div>${after}</div>`;
  const treeRow = (name, icon, fam, cls = "", more = "") => `<div class="row ${cls}" style="--depth:1"><span class="tw"></span>${ic(icon, `kind fam-${fam}`)}<span class="nm">${name}</span>${more}<span class="marks"><button class="mk" title="Hide">${ic("eye")}</button><button class="mk" title="Lock">${ic("lock-open")}</button></span></div>`;
  const tile = (name, n, cls = "", inner = "") => `<div class="tile t-mesh ${cls}"><span class="thw">${K.thumb(n)}${inner}</span><span class="tl-n">${ic("box")}<span class="ell">${name}</span></span></div>`;
  const group = (title, body, cls = "") => `<section class="sh-g ${cls}"><h2>${title}</h2>${body}</section>`;
  const box = (name, inner, cls = "") => `<figure class="sh-b ${cls}"><div class="sh-p">${inner}</div><figcaption>${name}</figcaption></figure>`;

  const parts = () => `<div class="sh-t"><div class="sh-r sh-h"><span></span>${COLS.map((c) => `<span>${c}</span>`).join("")}</div>` + [
    row("Main button", bt("Keep", "main"), { off: `<button class="bt main" disabled>Keep</button>` }),
    row("Button", bt("Refuse"), { off: `<button class="bt" disabled>Refuse</button>` }),
    row("Quiet button", bt("Dismiss", "ghost"), { off: `<button class="bt ghost" disabled>Dismiss</button>` }),
    row("Icon", `<button class="ib">${ic("plus")}</button>`, { chosen: `<button class="ib on">${ic("pin")}</button>`, off: `<button class="ib" disabled>${ic("undo-2")}</button>` }),
    row("Tool", `<button class="tl">${ic("move-3d")}</button>`, { chosen: `<div class="pill"><button class="tl on">${ic("move-3d")}</button><button class="tl">${ic("rotate-3d")}</button></div>`, off: `<button class="tl" disabled>${ic("scale-3d")}</button>` }),
    row("Tab", `<button class="ft">${ic("history")}<span>History</span></button>`, { chosen: `<div class="fts"><button class="ft on">${ic("terminal")}<span>Console</span><span class="cnt">1</span></button><button class="ft">${ic("history")}<span>History</span></button></div>` }),
    row("Named layout", `<button class="ws">${ic("palette")}<span>Material</span></button>`, { chosen: `<button class="ws on">${ic("map")}<span>Level</span></button>` }),
    row("Play", `<button class="tb tb-play">${ic("play")}Play</button>`, { chosen: `<button class="tb tb-play on">${ic("play")}Playing</button>`, off: `<button class="tb" disabled>${ic("square")}</button>` }),
    row("Number", num("1.20"), { chosen: `<span class="num typing"><span class="nv"><mark>1.20</mark></span><span class="un">m</span></span>`, off: f("", num("1.20"), "ro") }),
    row("Range", range("0.60", 60), { chosen: `<span class="num typing"><span class="nv"><mark>0.60</mark></span></span>` }),
    row("Choice", `<span class="enum"><span>Dynamic</span>${ic("chevrons-up-down")}</span>`),
    row("Asset", `<span class="asset">${K.thumb(0)}<span class="an">crate</span><button class="pick">${ic("crosshair")}</button></span>`),
    row("Tick box", `<span class="check">${ic("check")}</span>`, { chosen: `<span class="check on">${ic("check")}</span>` }),
    row("Row", treeRow("pillar", "box", "geometry"), { chosen: treeRow("crate small", "box", "geometry", "sel", `<span class="dot-over"></span>`), off: treeRow("lamp 4", "package", "prefab", "is-hidden") }),
    row("Search", `<label class="find">${ic("search")}<span class="ell">Search</span></label>`, { chosen: `<label class="find typing">${ic("search")}<span class="nv">lamp<i class="car"></i></span></label>` }),
    row("Menu entry", `<button class="mi">${ic("box")}<span>Group</span></button>`, { chosen: `<button class="mi cur">${ic("map")}<span>Level view</span></button>`, off: `<button class="mi" disabled>${ic("copy")}<span>Paste</span></button>` }),
  ].join("") + `</div>`;

  // What opens over the tiles, or moves with the pointer: drawn here once each, open.
  const menu = (entries, cls = "") => `<div class="pop s-in ${cls}">${entries.map((e) => (e ? `<button class="mi${e[3] ? " " + e[3] : ""}"${e[4] ? " disabled" : ""}>${e[0] ? ic(e[0]) : `<span class="ic"></span>`}<span>${e[1]}</span>${e[2] ? `<kbd>${e[2]}</kbd>` : ""}</button>` : `<i class="sep"></i>`)).join("")}</div>`;
  const keysOf = (rows) => rows.map(([name, keys]) => `<div class="ks"><span>${name}</span><kbd>${keys}</kbd></div>`).join("");
  const opens = () => `<div class="sh-bs tall">${[
    box("A menu of the bar", menu([["file-plus", "New level", ""], ["folder-open", "Open…", "Ctrl O"], ["save", "Write the level", "Ctrl S"], null, ["", "Quit", "Ctrl Q"]])),
    box("A choice, open", `<div class="sh-in"><span class="enum s-hover"><span>Opaque</span>${ic("chevrons-up-down")}</span>${menu([["check", "Opaque", "", "cur"], ["", "Mask", ""], ["", "Blend", ""]], "fit")}</div>`),
    box("A field's menu, on its label", menu([["rotate-ccw", "Revert to the prefab's value", ""], ["package", "Apply to sample", ""], null, ["copy", "Copy the field's path", ""]])),
    box("A tooltip, after half a second", `<div class="sh-in"><button class="ib s-hover">${ic("maximize")}</button><span class="tip">Frame the graph <kbd>F</kbd></span></div>`),
    box("A dialog", `<div class="pop s-in dlg"><h3>Write yard before you leave?</h3><p>3 steps are not written.</p><footer>${bt("Leave anyway", "ghost")}<span class="sp"></span>${bt("Stay")}${bt("Write and leave", "main")}</footer></div>`),
    box("The keys (F1)", `<div class="pop s-in keys"><label class="find">${ic("search")}<span class="ell">A command, or press its keys</span></label>${keysOf([["Frame the selection", "F"], ["Move, turn, scale", "W E R"], ["Group", "Ctrl G"], ["Play, stop", "F5, Shift F5"]])}</div>`),
    box("A color, picked", `<div class="pop s-in pick-c"><div class="sv"><i></i></div><div class="hue"><i></i></div><div class="v">${num("#C8963E", "", "hexn")}${["R", "G", "B"].map((axis, n) => `<span class="num"><b class="ax">${axis}</b><span class="nv">${[200, 150, 62][n]}</span></span>`).join("")}</div></div>`),
    box("A tile that floats", `<div class="pop s-in flo"><header class="ah"><div class="fts"><button class="ft on">${ic("history")}<span>History</span></button></div><span class="sp"></span><button class="ib">${ic("x")}</button></header><div class="hist"><div class="hs"><span class="hd"></span><span class="hn">Move crate small</span></div><div class="hs at"><span class="hd"></span><span class="hn">Turn crate small</span></div></div></div>`),
    box("Where a tab dragged lands", `<div class="drop"><i></i><i></i><i></i><b></b><span class="ft on">${ic("terminal")}<span>Console</span></span></div>`),
    box("An answer with code", `<div class="talk"><div class="said"><p>Two things keep <code>brick_normal</code> from being cooked:</p><ul><li>its side is not a multiple of 4;</li><li>it has no mips.</li></ul><div class="codeb"><button class="ib" title="Copy">${ic("copy")}</button><code>slime-cook cook assets/textures</code></div></div></div>`),
  ].join("")}</div>`;

  const sheet = () => `<div class="sheet scrolls">
    ${group("Every part, in every state", parts(), "wide")}
    ${group("A field", `<div class="sh-f">${f("as its prefab", num("1.00"))}${f("changed", num("1.35"), "over", `<button class="rv">${ic("rotate-ccw")}</button>`)}${f("driven by the game", num("0.41"), "ro")}${f("value refused", num("−0.20", "m", "bad"), "", "")}<p class="f-err">${ic("circle-alert")}Between 0 and 10</p>${f("asset missing", `<span class="asset bad">${ic("file-x")}<span class="an">brick_wet</span><button class="pick">${ic("crosshair")}</button></span>`)}<p class="f-err">${ic("circle-alert")}Not in the project any more</p>${f("several values", num("—", "", "mixed"))}</div>`)}
    ${group("An asset", `<div class="sh-as">${tile("crate", 0, "sel")}${tile("slab", 1, "cooking", `<span class="cook">${bar(64)}</span>`)}${tile("brick_normal", 2, "failed", `<span class="fail" title="Not cooked">${ic("circle-alert")}</span>`)}${`<div class="tile t-mesh"><span class="thw"><span class="th none">${ic("circle-dashed")}</span></span><span class="tl-n">${ic("box")}<span class="ell">column</span></span></div>`}</div><p class="sh-x">Chosen, cooking, refused, its image not drawn yet.</p>`)}
    ${group("What opens", opens(), "wide")}
    ${group("Nothing there", `<div class="sh-bs">${box("Inspector", note("mouse-pointer-2", "", "Select an entity to see its components."))}${box("Hierarchy, a search", note("search", "Nothing is named “lmap”", "", bt("Clear the search")))}${box("Console", note("circle-check", "Nothing to report", ""))}${box("Assets, a folder", note("folder", "This folder is empty", "Drop files here to add them to the project."))}</div>`, "wide")}
    ${group("It waits", `<div class="sh-bs">${box("Less than 0.2 s", note("", "", "Nothing shows: a flash would only disturb."))}${box("A tile that reads", bones(5))}${box("Something long, with its share", `<div class="note"><b>Cooking 12 assets</b>${bar(38, "5 done, about 20 s left")}${bt("Cancel", "ghost")}</div>`)}${box("Its share unknown", `<div class="note"><b>Asking the agent</b><span class="wait-t">12 s</span></div>`)}</div>`, "wide")}
    ${group("It went wrong", `<div class="sh-bs">${box("A level that cannot be read", note("file-warning", "yard.scene was not opened", "Line 212: <span class='mono'>translaton</span> is no field of <span class='mono'>transform</span>.", bt("Open the file") + bt("Another level", "ghost"), "is-err"))}${box("The view lost its graphics card", note("unplug", "The graphics card stopped answering", "The level is safe. The view starts again by itself.", "", "is-err"))}${box("A message", `<div class="toast s-in"><span class="ti">${ic("circle-alert")}</span><div><b>brick_normal was not cooked</b><p>3 000 × 3 000 is not a multiple of 4. The last cooked one stays in use.</p><div class="ta">${bt("Show in the console")}${bt("Dismiss", "ghost")}</div></div></div>`)}</div>`, "wide")}
  </div>`;

  return { note, bt, bar, bones, start, loading, recovered, changed, LEVELS, levels, consent, sheet, force };
})();
