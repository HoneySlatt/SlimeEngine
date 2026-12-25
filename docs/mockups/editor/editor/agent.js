// The agent's tile: a conversation with an agent of the person's own, beside the
// level. The agent works through the editor's operations, so each thing it does is a step that undo
// reverses (ADR-0099, ADR-0340), and it can show what it would change before it changes it (ADR-0209).
// Nothing runs here: the conversation is written in advance.

window.AGENT = (() => {
  const K = window.KIT;
  const { ic, stg, esc, D } = K;
  const S = K.S;

  // Five agents are used as they are: the editor starts the program installed on the machine and
  // speaks to it as its maker documents, so that each keeps its account and all that it can do. Any
  // other goes through the Agent Client Protocol. The engine's own comes later, for whoever wants to
  // install nothing (ADR-0375). The list says what the editor knows without starting anything: whether the
  // program is there. An agent tells whether it is signed in once it is chosen. What it waits for, if
  // anything, comes last: its button, and where it leads.
  const WHO = [
    ["claude", "Claude Code", "On this machine", "Opus 5.6"],
    ["codex", "Codex", "On this machine", "GPT-6.3"],
    ["antigravity", "Antigravity", "On this machine", "Gemini 4 Neon"],
    ["opencode", "OpenCode", "On this machine", "Local"],
    ["grok", "Grok Build", "Not on this machine", "", "", "Get it", "absent"],
    ["own", "The engine's own agent", "Nothing to install: your API key, or a local model", "Your key", "11"],
  ];
  const OTHER = ["Another agent", "Any that speaks the Agent Client Protocol"];
  const TALKS = [["Evening in the yard", "Claude Code", "now", "on"], ["Colliders of the wall", "Codex", "11:32"], ["Why brick_normal is refused", "Claude Code", "yesterday"]];
  const iconOf = (id) => (id === "own" ? "sparkles" : "bot");
  const who = () => WHO.find(([id]) => id === S.who) || WHO[0];
  const how = () => window.STATES.LEVELS.find(([id]) => id === S.how) || window.STATES.LEVELS[0];
  // Who drives the editor from the tile: named in the bar for as long as the conversation is open, the
  // tile shown or not (ADR-0321).
  const spoken = () => {
    if (S.agent === "1") S.talked = !["first", "absent", "signin"].includes(S.talk);
    return S.talked ? who()[1] : "";
  };

  // What the agent proposes: the entities it would change.
  const TOUCHED = ["sun", "lamp1", "lamp2", "lamp3", "lamp2-light"];
  const STEPS = [
    ["sun", "sun", "illuminance", "90 000", "900 lx"],
    ["sun", "sun", "color", "#FFF4E0", "#FF9E5E"],
    ["lightbulb", "lamp 1, 2, 3", "color", "#FF1A0D", "#FFB46B"],
    ["lightbulb", "lamp 1, 2, 3", "intensity", "400", "1 200 cd"],
  ];
  const PLAN = [["done", "Read the lights of lights.scene"], ["done", "Lower the sun and warm it"], ["done", "Warm three lamps"], ["done", "Look at the ring in the view"]];

  const swatch = (v) => (v[0] === "#" ? `<i class="sw" style="background:${v}"></i>` : "");
  // Each change has its tick: one taken off is left out of what is kept.
  const step = ([icon, name, what, from, to], n) => `<div class="stp${out(n) ? " out" : ""}"><button class="check${out(n) ? "" : " on"}" role="checkbox" aria-checked="${!out(n)}" data-act="leaveStep" data-v="${n}" title="${out(n) ? "Take it too" : "Leave it out"}">${ic("check")}</button>${ic(icon)}<b>${name}</b><span class="ell">${what}</span><span class="mono ft-v">${swatch(from) || from}${ic("arrow-right")}${swatch(to) || to}</span></div>`;

  const out = (n) => (S.left || []).includes(n);
  const keep = () => (S.left?.length ? `Keep ${STEPS.length - S.left.length}` : "Keep");
  const proposal = () => {
    if (S.eve === "kept") return `<div class="card done">${ic("check")}<span>Kept as one step.</span><span class="sp"></span><button class="bt ghost" data-act="proposal" data-v="" title="Undoes this step, and those made since: it says how many first">Back to before it</button></div>`;
    if (S.eve === "refused") return `<div class="card done">${ic("x")}<span>Refused. Nothing changed.</span></div>`;
    return `<div class="card"><header>${ic("git-compare")}<b>4 changes, not applied yet</b></header>${STEPS.map(step).join("")}
      <footer><button class="bt" data-act="proposal" data-v="refused">Refuse</button><button class="bt main" data-act="proposal" data-v="kept"${S.left?.length === STEPS.length ? " disabled" : ""}>${keep()}</button><span class="sp"></span><button class="bt ghost" data-act="proposal" data-v="${S.eve === "preview" ? "" : "preview"}">${S.eve === "preview" ? "Hide in the view" : "Show in the view"}</button></footer></div>`;
  };

  // The tile opened for the first time: who can be talked to, and what for.
  const found = (icon, name, state, stage, button) => `<div class="hr">${ic(icon)}<span><b>${name}${stg(stage)}</b><small>${state}</small></span>${button}</div>`;
  const first = () => `<div class="hello"><h3>Talk to an agent</h3><p>It sees what you select and works in the editor with you. Each change it makes is a step that you can undo.</p>
    <div class="hl">${WHO.map(([id, name, state, , stage, button, to], n) => found(iconOf(id), name, state, stage, `<button class="bt${n ? "" : " main"}" data-act="${button ? "talk" : "who"}" data-v="${to || id}">${button || "Talk"}</button>`)).join("")}${found("plus", ...OTHER, "", `<button class="bt" data-act="talk" data-v="first">Add</button>`)}</div>
    <p class="hs-n">Each runs on this machine, with your own account. Nothing is sent until you write.</p></div>`;

  // What the agent asks before it acts outside the editor, by its own rules: undo does not reach there.
  // Refuse stands first, as in uwui's own prompt.
  const asking = () => `<div class="card ask"><header>${ic("square-terminal")}<b>Run a command?</b></header><code>slime-cook cook assets/textures --only brick_normal</code><p>In the project's folder. Ctrl Z does not undo a command.</p>
    <footer><button class="bt" data-act="talk" data-v="">Refuse</button><button class="bt" data-act="talk" data-v="">Allow this time</button><button class="bt ghost" data-act="talk" data-v="">Always allow it</button></footer></div>`;
  const TROUBLE = {
    signin: ["key-round", "OpenCode is not signed in", "It signs in with its own window. The editor never sees your password.", "Sign in"],
    absent: ["download", "Grok Build is not on this machine", "Install it from its maker, then it shows here by itself.", "Where to find it"],
    limit: ["clock-alert", "Your Claude plan has reached its limit", "It starts again at 14:00. The conversation stays here.", "Talk to Codex"],
    lost: ["unplug", "Claude Code stopped", "What it had done is kept, and is in the history.", "Start it again"],
  };
  const trouble = () => { const [icon, title, text, button] = TROUBLE[S.talk]; return `<div class="card ask"><header>${ic(icon)}<b>${title}</b></header><p>${text}</p><footer><button class="bt" data-act="talk" data-v="">${button}</button></footer></div>`; };

  const talk = () => S.talk === "first" ? first() : `
    <div class="you"><span>Make the yard an evening. The ring stays the brightest thing.</span><div class="ctx"><span class="cxt">${ic("map")}yard</span></div></div>
    <div class="said"><p>The sun goes low and warm, three lamps come up, and the ring keeps its glow.</p></div>
    <details class="plan"><summary>${ic("circle-check")}<span>4 of 4 done, 38 s</span>${ic("chevron-down")}</summary>${PLAN.map(([state, text]) => `<div class="pli ${state}">${ic("check")}<span>${text}</span></div>`).join("")}</details>
    ${proposal()}
    <div class="said"><p>lamp 4 has no light, so it stays dark. Should it get the same one as the others?</p><div class="picks"><button class="bt" data-act="say" data-v="Give lamp 4 the same light.">Give it one</button><button class="bt" data-act="say" data-v="Leave lamp 4 dark.">Leave it dark</button></div></div>
    ${(S.said || []).map(([by, text]) => (by === "you" ? `<div class="you"><span>${esc(text)}</span></div>` : `<div class="said"><p>${esc(text)}</p></div>`)).join("")}
    ${S.talk === "asking" ? asking() : TROUBLE[S.talk] ? trouble() : ""}
    ${working() ? `<div class="said busy" role="status">${ic("bot")}<span>Working, ${S.busy ? 1 : 12} s</span></div>` : ""}`;
  // What says that it works stands still, its seconds apart: nothing moves for minutes beside the level.
  const working = () => S.busy || S.talk === "working";

  const pick = (list, on, act) => list.map(([id, name, note, , stage, , to]) => `<button class="opt${id === on ? " cur" : ""}" data-act="${to ? "talk" : act}" data-v="${to || id}">${ic(iconOf(id))}<span><b>${name}${stg(stage)}</b><small>${note}</small></span>${id === on ? ic("check", "ok") : ""}</button>`).join("");
  const popover = () => {
    if (S.over === "who") return `<div class="pop who-p"><h5>Who you talk to</h5>${pick(WHO, who()[0], "who")}<button class="opt" data-act="over" data-v="">${ic("plus")}<span><b>${OTHER[0]}</b><small>${OTHER[1]}</small></span></button><p>Each runs on this machine, with your own account. Nothing is sent until you write.</p></div>`;
    if (S.over === "how") return `<div class="pop who-p"><h5>What it may do here</h5>${window.STATES.levels(how()[0], "how")}<p>On this machine, its files and its commands follow its own rules.</p></div>`;
    return "";
  };

  // What goes with the next message: what is selected, and what was sent here from elsewhere.
  const contexts = () => [
    ...(S.ws === "material" ? [["sliders-horizontal", "Remap", "Remap"]] : S.ws === "animation" ? [["arrow-right", "Idle to Move", "Idle to Move"]] : []).filter(([, , id]) => !(S.less || []).includes(id)),
    ...(S.ws === "material" || S.ws === "animation" ? [] : K.selected()).filter((e) => !(S.less || []).includes(e.id)).map((e) => [D.KINDS[e.kind].icon, e.name, e.id]),
    ...(S.ctx || []).map(([icon, name]) => [icon, name, name]),
  ];
  const composer = () => `<div class="cmp">
    <div class="ctx">${contexts().map(([icon, name, id]) => `<span class="cxt">${ic(icon)}<span class="ell">${esc(name)}</span><button data-act="leaveOut" data-v="${esc(id)}" title="Leave it out">${ic("x")}</button></span>`).join("")}<button class="cxt add" data-act="attach" data-v="camera|The view as it is" title="Add the view, a file, an entity (@)">${ic("plus")}</button></div>
    <textarea id="ask" rows="2" placeholder="Ask, or say what to change" spellcheck="false"></textarea>
    <div class="cmp-b"><button class="tx" data-act="over" data-v="who" title="Who you talk to">${ic("bot", "bot")}${who()[1]}${ic("chevron-down")}</button><button class="tx" title="The model, as the agent offers them">${who()[3]}${ic("chevron-down")}</button><button class="tx" data-act="over" data-v="how" title="What it may do">${ic(how()[3])}${how()[1]}${ic("chevron-down")}</button><span class="sp"></span>${working() ? `<button class="go stop" data-act="quit" title="Stop it. What it did stays, and can be undone">${ic("square")}</button>` : `<button class="go" data-act="send" title="Send (Enter)">${ic("arrow-up")}</button>`}</div>
    ${popover()}</div>`;

  const head = () => S.talk === "first" ? `<span class="sp"></span>` : `<button class="tx talks" data-act="over" data-v="talks" title="Your conversations"><span class="ell">${TALKS[0][0]}</span>${ic("chevron-down")}</button>${S.over === "talks" ? `<div class="pop talks-p"><h5>Conversations of this project</h5>${TALKS.map(([name, by, when, on]) => `<button class="opt${on ? " cur" : ""}" data-act="over" data-v="">${ic("message-square")}<span><b>${name}</b><small>${by}, ${when}</small></span></button>`).join("")}</div>` : ""}<span class="sp"></span><button class="ib" title="New conversation">${ic("plus")}</button>`;
  const body = () => `<div class="chat"><div class="talk scrolls">${talk()}</div>${composer()}</div>`;

  // --- What it shows in the view -------------------------------------------------------------------

  const evening = () => S.eve === "preview" || S.eve === "kept";
  const under = () => {
    if (!evening()) return "";
    const glow = (x, y, size, color) => `<i class="glow" style="${K.place(x, y)};--g:${size};--c:${color}"></i>`;
    return `<div class="eve${S.eve === "kept" ? " whole" : ""}"><img class="shot" src="assets/yard.webp" alt="" draggable="false"><i class="dusk"></i>${glow(1048, 660, "34cqw", "255,170,90")}${glow(516, 440, "26cqw", "255,170,90")}${glow(876, 312, "16cqw", "255,170,90")}${glow(1020, 582, "26cqw", "70,225,235")}</div>`;
  };
  const over = () => (S.eve === "preview" ? `<div class="cut" title="Drag to compare"><i>${ic("chevrons-left-right")}</i></div><span class="cut-n a">Now</span><span class="cut-n b">Proposed</span>
    <div class="offer">${ic("bot")}<span>${who()[1]} proposes ${STEPS.length - (S.left?.length || 0)} changes</span><button class="bt" data-act="proposal" data-v="refused">Refuse</button><button class="bt main" data-act="proposal" data-v="kept">${keep()}</button></div>` : "");

  const say = (text) => {
    if (!text.trim()) return;
    (S.said ||= []).push(["you", text]);
    S.busy = true; S.ctx = []; S.less = [];
    setTimeout(() => { if (!S.busy) return; S.busy = false; S.said.push(["agent", "This is a mock-up, so no agent answers here."]); K.draw(); }, 1100);
  };
  const acts = {
    proposal: (el) => { S.eve = el.dataset.v; },
    leaveStep: (el) => { const n = Number(el.dataset.v); S.left = out(n) ? S.left.filter((other) => other !== n) : [...(S.left || []), n]; },
    quit: () => { S.busy = false; if (S.talk === "working") S.talk = ""; },
    who: (el) => { S.who = el.dataset.v; S.talk = S.over = ""; },
    how: (el) => { S.how = el.dataset.v; S.over = ""; },
    attach: (el) => { (S.ctx ||= []).push(el.dataset.v.split("|")); S.agent = "1"; },
    leaveOut: (el) => { const v = el.dataset.v; (S.less ||= []).push(v); S.ctx = (S.ctx || []).filter(([, name]) => name !== v); },
    talk: (el) => { S.talk = el.dataset.v; S.over = ""; },
    say: (el) => say(el.dataset.v),
    send: () => say(document.getElementById("ask")?.value || ""),
  };
  // After a render: Enter sends, the talk stays at its foot, and the border between now and the
  // proposal is dragged.
  const after = (frame) => {
    const ask = frame.querySelector("#ask");
    ask?.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" || event.shiftKey) return;
      event.preventDefault();
      say(ask.value);
      K.draw();
      document.getElementById("ask")?.focus();
    });
    const list = frame.querySelector(".talk"), count = (S.said || []).length + (S.busy ? 0.5 : 0);
    if (list && S.talk && S.talk !== "first") list.scrollTop = list.scrollHeight;
    if (list && S.saw !== count) { if (S.saw !== undefined) list.scrollTop = list.scrollHeight; S.saw = count; }
    const cut = frame.querySelector(".cut"), view = cut?.parentElement;
    if (!cut) return;
    view.style.setProperty("--cut", (S.cut ?? 50) + "%");
    cut.addEventListener("pointerdown", (down) => {
      down.preventDefault();
      const move = (event) => { const r = view.getBoundingClientRect(); S.cut = Math.min(96, Math.max(4, (100 * (event.clientX - r.left)) / r.width)); view.style.setProperty("--cut", S.cut + "%"); };
      const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
    });
  };
  const touched = () => (S.eve === "preview" ? TOUCHED : []);
  return { head, body, under, over, acts, after, touched, evening, spoken };
})();
