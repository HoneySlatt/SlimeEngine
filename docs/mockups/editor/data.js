// What the mock-up shows: one level, one selection, the same panels' content.
// The level is the examples' yard, as `examples/assets/yard.scene` places it, split into three
// files as ADR-0362 allows: a file holds entities and is in no identity.

window.DATA = (() => {
  // kind -> its icon and its family of colour.
  const KINDS = {
    level: { icon: "map", family: "level" },
    prefab: { icon: "package", family: "prefab" },
    mesh: { icon: "box", family: "geometry" },
    group: { icon: "square-dashed", family: "geometry" },
    point: { icon: "lightbulb", family: "light" },
    sun: { icon: "sun", family: "light" },
    spot: { icon: "flashlight", family: "light" },
    camera: { icon: "video", family: "camera" },
    sound: { icon: "volume-2", family: "sound" },
    trigger: { icon: "scan", family: "logic" },
    marker: { icon: "flag", family: "logic" },
  };

  // The tree, written nested: [id, name, kind, options, children].
  const TREE = [
    "yard", "yard", "level", { file: "yard.scene" }, [
      ["sample", "sample", "prefab", { prefab: "sample", file: "yard.scene" }, [
        ["crate", "crate", "mesh", {}, [
          ["crate-s", "crate small", "mesh", { over: 2 }, []],
        ]],
        ["floor", "floor", "mesh", { locked: true }, []],
        ["props", "props", "group", {}, [
          ["pillar", "pillar", "mesh", {}, []],
          ["sphere", "sphere", "mesh", {}, []],
        ]],
        ["ring", "ring", "mesh", { driven: true }, []],
        ["wall", "wall", "mesh", {}, []],
      ]],
      ["sun", "sun", "sun", { file: "lights.scene" }, []],
      ["spot", "spot", "spot", {}, []],
      ["lamp1", "lamp 1", "prefab", { prefab: "lamp", over: 1, closed: true }, [
        ["lamp1-post", "post", "mesh", {}, []],
      ]],
      ["lamp2", "lamp 2", "prefab", { prefab: "lamp", over: 2 }, [
        ["lamp2-post", "post", "mesh", {}, []],
        ["lamp2-bulb", "bulb", "mesh", {}, []],
        ["lamp2-light", "light", "point", { over: 1 }, []],
      ]],
      ["lamp3", "lamp 3", "prefab", { prefab: "lamp", over: 1, closed: true }, [
        ["lamp3-post", "post", "mesh", {}, []],
      ]],
      ["lamp4", "lamp 4", "prefab", { prefab: "lamp", over: 2, closed: true, hidden: true }, [
        ["lamp4-post", "post", "mesh", {}, []],
      ]],
      ["start", "player start", "marker", { file: "play.scene" }, []],
      ["pickup", "ring pickup", "trigger", { stage: "7" }, []],
      ["camera", "camera", "camera", {}, []],
      ["ambience", "ambience", "sound", { stage: "7", agent: "Claude" }, []],
    ],
  ];

  const entities = [];
  const byId = {};
  const walk = (node, depth, parent, path) => {
    const [id, name, kind, options, children] = node;
    const identity = path ? `${path}/${name}` : name;
    const entity = { id, name, kind, depth, parent, identity, children: children.map((c) => c[0]), ...options };
    entities.push(entity);
    byId[id] = entity;
    for (const child of children) walk(child, depth + 1, id, identity);
  };
  walk(TREE, 0, null, "");

  // Where each entity shows in the render, in the image's own pixels (1852 x 920): its outline and
  // the place of the handles.
  const SHAPES = {
    "crate-s": { poly: [[985, 419], [1024, 411], [1047, 427], [1045, 462], [1005, 475], [986, 455]], pivot: [1016, 458] },
    crate: { poly: [[970, 476], [984, 456], [985, 419], [1024, 411], [1047, 427], [1046, 458], [1055, 455], [1048, 530], [1036, 545], [971, 539]], pivot: [1010, 532] },
    wall: { poly: [[715, 498], [735, 491], [934, 566], [934, 642], [919, 656], [724, 570]], pivot: [826, 606] },
    sphere: { circle: [891, 462, 31], pivot: [891, 490] },
    pillar: { poly: [[755, 414], [776, 404], [798, 414], [804, 518], [763, 506]], pivot: [781, 508] },
    props: { poly: [[755, 414], [776, 404], [798, 414], [800, 450], [862, 448], [891, 430], [922, 462], [891, 494], [804, 518], [763, 506]], pivot: [836, 500] },
    ring: { ellipse: [1020, 582, 46, 30], pivot: [1020, 586] },
    floor: { poly: [[607, 558], [858, 412], [1206, 497], [1010, 748]], pivot: [908, 560] },
    spot: { circle: [924, 531, 19], pivot: [924, 531] },
    lamp1: { poly: [[1023, 660], [1048, 636], [1074, 660], [1072, 692], [1060, 832], [1036, 838], [1014, 828], [1022, 692]], pivot: [1037, 828] },
    lamp2: { poly: [[499, 440], [516, 422], [534, 440], [536, 456], [563, 560], [547, 570], [530, 566], [506, 458]], pivot: [546, 562] },
    lamp3: { poly: [[866, 310], [876, 300], [887, 310], [887, 322], [889, 398], [870, 398], [867, 322]], pivot: [879, 396] },
    lamp4: { poly: [[1261, 386], [1274, 373], [1288, 386], [1288, 400], [1270, 497], [1243, 494], [1259, 400]], pivot: [1256, 493] },
    "lamp2-light": { circle: [516, 440, 20], pivot: [516, 440] },
  };
  SHAPES["lamp2-post"] = { poly: [[506, 458], [536, 456], [563, 560], [547, 570], [530, 566]], pivot: [546, 562] };
  SHAPES["lamp2-bulb"] = { circle: [516, 440, 18], pivot: [516, 440] };

  // The components of an entity, as the inspector shows them. A field: [label, type, value, flags].
  // Flags: over (changed from its prefab), ro (driven, read-only), stage.
  const vec = (x, y, z, unit) => ({ x, y, z, unit });
  const transform = (t, r, s, flags = {}) => ({
    name: "Transform", icon: "move-3d", family: "geometry", fields: [
      ["translation", "vec3", vec(...t, "m"), flags.translation || {}],
      ["rotation", "vec3", vec(...r, "°"), flags.rotation || {}],
      ["scale", "num", { v: s }, flags.scale || {}],
      ["stretch", "vec3", vec("1", "1", "1", ""), flags.stretch || {}],
    ],
  });
  const collider = (shape, size) => ({
    name: "Collider", icon: "cuboid", family: "logic", stage: "7", fields: [
      ["shape", "enum", { v: shape }, {}],
      ["size", "vec3", vec(...size, "m"), {}],
      ["sensor", "bool", { v: false }, {}],
    ],
  });
  const meshes = (mesh, thumb, material, materialThumb) => ({
    name: "Meshes", icon: "box", family: "geometry", fields: [
      ["mesh", "asset", { v: mesh, kind: "mesh", thumb }, {}],
      ["material", "asset", { v: material, kind: "material", thumb: materialThumb }, {}],
    ],
  });
  const material = (color, roughness, flags = {}, emissive = "#000000", strength = "0.00") => ({
    name: "MaterialValues", icon: "palette", family: "material", fields: [
      ["base_color", "color", { v: color }, flags.base_color || {}],
      ["metallic", "range", { v: "0.00", p: 0 }, {}],
      ["roughness", "range", { v: roughness, p: Math.round(parseFloat(roughness) * 100) }, flags.roughness || {}],
      ["normal_scale", "num", { v: "1.00" }, {}],
      ["occlusion_strength", "range", { v: "1.00", p: 100 }, {}],
      ["emissive", "color", { v: emissive }, {}],
      ["emissive_strength", "num", { v: strength }, {}],
      ["alpha_mode", "enum", { v: "Opaque" }, {}],
    ],
  });
  const lamp = (x, z, more = []) => [
    transform([x, "0", z], ["0", "0", "0"], "1", { translation: { over: true } }),
    { name: "Lamp", icon: "lamp", family: "logic", note: "A marker of the game: it has no field.", fields: [] },
    ...more,
  ];

  const COMPONENTS = {
    yard: [transform(["0", "0", "0"], ["0", "0", "0"], "1")],
    sample: [transform(["0", "0", "0"], ["0", "0", "0"], "1")],
    crate: [transform(["1.2", "0", "-0.6"], ["0", "0", "0"], "1"), meshes("crate.mesh", 0, "wood.material", 9), material("#B98A3A", "0.70"), collider("Box", ["1", "1", "1"])],
    "crate-s": [
      transform(["0.1", "1", "-0.05"], ["18", "0", "0"], "0.7", { rotation: { over: true } }),
      meshes("crate.mesh", 0, "wood.material", 9),
      material("#C8963E", "0.62", { roughness: { over: true } }),
      collider("Box", ["0.7", "0.7", "0.7"]),
    ],
    floor: [transform(["0", "0", "0"], ["0", "0", "0"], "1"), meshes("floor.mesh", 1, "tiles.material", 17), material("#BFC1BE", "0.85"), collider("Box", ["8", "0.1", "8"])],
    props: [transform(["-1", "0", "-1"], ["0", "0", "0"], "1")],
    pillar: [transform(["-0.4", "0", "-0.2"], ["0", "0", "0"], "1"), meshes("pillar.mesh", 4, "steel.material", 14), material("#59626B", "0.35"), collider("Cylinder", ["0.5", "2", "0.5"])],
    sphere: [transform(["0.6", "0.5", "0.2"], ["0", "0", "0"], "1"), meshes("sphere.mesh", 3, "paint.material", 15), material("#E0584A", "0.40"), collider("Sphere", ["1", "1", "1"])],
    ring: [
      transform(["1.6", "0.35", "1.1"], ["0", "0", "0"], "1", { translation: { ro: true }, rotation: { ro: true }, scale: { ro: true }, stretch: { ro: true } }),
      { name: "Driven", icon: "joystick", family: "logic", note: "The game computes these at each step: they are read-only, and a save keeps the file's.", fields: [["components", "text", { v: "Transform" }, { ro: true }]] },
      meshes("ring.mesh", 5, "glow.material", 16),
      material("#1B6E78", "0.30", {}, "#30C0CD", "4.00"),
    ],
    wall: [transform(["-1.4", "0", "1.2"], ["-28", "0", "0"], "1"), meshes("wall.mesh", 2, "brick.material", 8), material("#A8473A", "0.90"), collider("Box", ["3", "1", "0.25"])],
    sun: [
      transform(["0", "8", "0"], ["-40", "-55", "0"], "1"),
      { name: "Light", icon: "sun", family: "light", variant: "Directional", fields: [
        ["color", "color", { v: "#FFF4E0" }, {}],
        ["illuminance", "num", { v: "90 000", unit: "lx" }, {}],
        ["casts_shadows", "bool", { v: true }, {}],
        ["shadow_distance", "option", { v: "40", unit: "m", on: true }, {}],
        ["in_sky", "bool", { v: true }, {}],
      ] },
    ],
    spot: [
      transform(["0.2", "1.4", "0.9"], ["0", "-60", "0"], "1"),
      { name: "Light", icon: "flashlight", family: "light", variant: "Spot", fields: [
        ["color", "color", { v: "#FFFFFF" }, {}],
        ["intensity", "num", { v: "800", unit: "cd" }, {}],
        ["range", "option", { v: "12", unit: "m", on: true }, {}],
        ["inner_cone_angle", "num", { v: "0.35", unit: "rad" }, {}],
        ["outer_cone_angle", "num", { v: "0.60", unit: "rad" }, {}],
        ["casts_shadows", "bool", { v: true }, {}],
      ] },
    ],
    lamp1: lamp("3.5", "3.5"),
    lamp2: lamp("-3.5", "3.5"),
    lamp3: lamp("-3.5", "-3.5"),
    lamp4: lamp("3.5", "-3.5"),
    "lamp2-light": [
      transform(["0", "2.1", "0"], ["0", "0", "0"], "1"),
      { name: "Light", icon: "lightbulb", family: "light", variant: "Point", fields: [
        ["color", "color", { v: "#FF1A0D" }, { over: true }],
        ["intensity", "num", { v: "400", unit: "cd" }, {}],
        ["range", "option", { v: "", unit: "m", on: false }, {}],
      ] },
    ],
    start: [transform(["0", "0", "2.5"], ["180", "0", "0"], "1")],
    pickup: [transform(["1.6", "0.35", "1.1"], ["0", "0", "0"], "1"), collider("Sphere", ["0.8", "0.8", "0.8"])],
    camera: [transform(["6", "4.5", "7"], ["38", "-24", "0"], "1")],
    ambience: [transform(["0", "1", "0"], ["0", "0", "0"], "1")],
  };
  for (const id of ["lamp1-post", "lamp2-post", "lamp3-post", "lamp4-post"]) {
    COMPONENTS[id] = [transform(["0", "0", "0"], ["0", "0", "0"], "1"), meshes("post.mesh", 11, "steel.material", 14), material("#59626B", "0.35")];
  }
  COMPONENTS["lamp2-bulb"] = [transform(["0", "2.1", "0"], ["0", "0", "0"], "1"), meshes("sphere.mesh", 3, "paint.material", 15), material("#E0584A", "0.40")];

  // The asset browser: folders, then what the open folder holds. `thumb` is a tile of thumbs.webp.
  const FOLDERS = [
    ["assets", 0, true], ["meshes", 1, false], ["materials", 1, false], ["textures", 1, false],
    ["prefabs", 1, false], ["levels", 1, false], ["sounds", 1, false, "7"], ["sequences", 1, false, "9b"],
  ];
  const ASSETS = [
    ["crate", "mesh", 0], ["wall", "mesh", 2], ["pillar", "mesh", 4], ["sphere", "mesh", 3],
    ["ring", "mesh", 5], ["floor", "mesh", 1], ["lamp", "prefab", 6], ["sample", "prefab", 12],
    ["brick", "material", 8], ["wood", "material", 9], ["tiles", "texture", 7], ["sky", "texture", 10],
    ["shapes", "prefab", 13], ["post", "mesh", 11],
  ];

  // The console: the editor's and the played game's lines.
  const LOG = [
    ["12:04:31", "info", "slime_editor", "opened assets/yard.scene, 3 files, 26 entities"],
    ["12:04:31", "info", "slime_cook", "cooked 14 assets in 0.23 s, nothing changed"],
    ["12:06:02", "info", "slime_editor::play", "built `world` in 2.8 s"],
    ["12:06:03", "info", "slime_editor::play", "the game gave control after 0.42 s"],
    ["12:06:19", "warn", "world", "lamp 4 has no light: its `Lamp` lights nothing"],
    ["12:07:44", "error", "slime_cook", "textures/brick_normal.png: 3 000 × 3 000 is not a multiple of 4, as BC5 asks"],
    ["12:07:44", "info", "slime_cook", "kept the last cooked brick_normal"],
    ["12:08:10", "info", "slime_editor", "wrote lights.scene and play.scene, 4 steps"],
  ];

  // The history: steps with their authors (ADR-0340). `at` is where the level stands.
  const HISTORY = [
    ["Open the level", "", "12:04"],
    ["Place lamp 1 to lamp 4", "Claude Code", "12:05"],
    ["Change lamp 2/light, Light.Point.color", "Claude Code", "12:05"],
    ["Remove lamp 4/light", "Claude Code", "12:05"],
    ["Add ambience", "Claude Code", "12:07"],
    ["Move wall", "", "12:09"],
    ["Turn crate small", "", "12:09"],
    ["Change crate small, MaterialValues.roughness", "", "12:10", "at"],
    ["Rename ring pickup", "", "12:11", "undone"],
    ["Move camera", "", "12:11", "undone"],
  ];

  const MENUS = ["File", "Edit", "View", "Play", "Help"];

  // The editor's tools, by the stage that brings each: what the organisation has to fit.
  const TOOLS = [
    ["hierarchy", "Hierarchy", "list-tree", "6c"], ["inspector", "Inspector", "sliders-horizontal", "6c"],
    ["assets", "Assets", "folder", "6c"], ["history", "History", "history", "6c"], ["console", "Console", "square-terminal", "6c"],
    ["profiler", "Profiler", "activity", "7"], ["physics", "Physics", "cuboid", "7"], ["animation", "Animation", "person-standing", "7"],
    ["mixer", "Mixer", "audio-lines", "7"], ["input", "Input", "gamepad-2", "7"], ["rewind", "Rewind", "rotate-ccw", "7"],
    ["tiles", "Tile map", "grid-3x3", "7b"], ["scripts", "Scripts", "braces", "8"],
    ["look", "Look", "palette", "9a"], ["lights", "Lights", "lightbulb", "9a"], ["quality", "Quality", "gauge", "9a"],
    ["material", "Material graph", "workflow", "9b"], ["states", "State machine", "waypoints", "9b"],
    ["sequencer", "Sequencer", "clapperboard", "9b"], ["particles", "Particles", "sparkles", "9b"],
    ["story", "Dialogue and quests", "message-square", "9b"], ["tables", "Data tables", "table-2", "9b"],
    ["ai", "Behaviours", "network", "9b"], ["navmesh", "Navigation", "route", "9b"], ["build", "Build and devices", "rocket", "9b"],
  ];

  return { KINDS, entities, byId, SHAPES, COMPONENTS, FOLDERS, ASSETS, LOG, HISTORY, MENUS, TOOLS, IMAGE: [1852, 920] };
})();
