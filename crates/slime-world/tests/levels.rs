//! Levels of several files, the identities that entities had before, and scene files of layout 1
//! (`docs/adr/0362-levels-of-several-files.md`), through the public API.

use std::collections::BTreeMap;

use slime_assets::{AssetId, CookedScene};
use slime_reflect::{Path, Reflect, Value};
use slime_world::{
    Component, Entity, Name, PersistentId, SceneError, SceneLibrary, Transform, World, Written,
    upgrade_scene,
};

/// A lever that opens a door.
#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(name = "test::Opens")]
struct Opens {
    door: Entity,
}
impl Component for Opens {}

/// A door, whose opening was in degrees at version 1.
#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(name = "test::Door", version = 2, upgrade = radians)]
struct Door {
    opening: f32,
}
impl Component for Door {}

fn radians(_from: u32, mut value: Value, _partial: bool) -> Result<Value, String> {
    if let Some(Value::F64(opening)) = value.get_mut(&Path::default().field("opening")) {
        *opening = opening.to_radians();
    }
    Ok(value)
}

const LAMP: AssetId = AssetId::from_u128(2);
const ZONE: AssetId = AssetId::from_u128(3);
const NORTH: AssetId = AssetId::from_u128(4);
const SOUTH: AssetId = AssetId::from_u128(5);
const STALL: AssetId = AssetId::from_u128(6);

const LAMP_FILE: &str = r#"layout = 2

[entities.post.components]
Name = "post"

[entities.light]
parent = "post"

[entities.light.components.Light.Point]
color = { r = 1.0, g = 0.5, b = 0.25, a = 1.0 }
intensity = 40.0
range = 8.0
"#;

/// A level of three files, as the engine writes them: a lever of one opens a door of another, and
/// one hangs on the other's.
const ZONE_FILE: &str = r#"layout = 2

[assets]
lamp = { id = "00000000-0000-0000-0000-000000000002", path = "lamp.scene" }
north = { id = "00000000-0000-0000-0000-000000000004", path = "north.scene" }
south = { id = "00000000-0000-0000-0000-000000000005", path = "south.scene" }

[parts.north]
scene = "north"

[parts.south]
scene = "south"

[root.components.Transform]
translation = { x = 1.0, y = 0.0, z = 0.0 }

[entities.wall]
components = { Name = "wall" }

[entities.gate]
prefab = "lamp"
parent = "wall"

[entities.gate.changed.light.Light]
Point = { intensity = 10.0 }
"#;

const NORTH_FILE: &str = r#"layout = 2

[assets]
lantern = { id = "00000000-0000-0000-0000-000000000002" }

[entities.lever.components]
Name = "lever"
"test::Opens" = { door = "door" }

[entities.torch]
prefab = "lantern"

[entities.torch.changed.".".Transform]
translation = { x = 3.0 }

[entities.torch.added.post]
"test::Opens" = { door = "gate/light" }

[entities.torch.removed]
entities = ["light"]
"#;

const SOUTH_FILE: &str = r#"layout = 2

[entities.door]
versions = { "test::Door" = 2 }

[entities.door.components]
Name = "door"
"test::Door" = { opening = 1.5 }

[entities.handle]
parent = "door"
components = { Name = "handle" }
"#;

fn world() -> World {
    let mut world = World::new();
    world.register::<Opens>();
    world.register::<Door>();
    world
}

fn library(files: &[(AssetId, &str, &str)]) -> SceneLibrary {
    let mut scenes = SceneLibrary::new();
    for &(id, name, text) in files {
        scenes.insert_file(id, name, text);
    }
    scenes
}

fn zone() -> SceneLibrary {
    library(&[
        (LAMP, "lamp", LAMP_FILE),
        (ZONE, "zone", ZONE_FILE),
        (NORTH, "north", NORTH_FILE),
        (SOUTH, "south", SOUTH_FILE),
    ])
}

fn spawned(scenes: &mut SceneLibrary) -> (World, Entity) {
    let mut world = world();
    let scene = scenes.resolve(world.registry(), ZONE).expect("resolved");
    let root = world.spawn_scene("zone", &scene).expect("spawned");
    world.settle();
    (world, root)
}

fn entity(world: &World, id: &str) -> Entity {
    let id: PersistentId = id.parse().expect("an identity");
    world.find(&id).unwrap_or_else(|| panic!("no `{id}`"))
}

/// The texts of the zone's three files, in their order.
fn texts(written: &Written) -> [&str; 3] {
    let [north, south] = &written.parts[..] else {
        panic!("two parts: {written:?}");
    };
    assert_eq!((north.scene, south.scene), (NORTH, SOUTH));
    [&written.text, &north.text, &south.text]
}

/// The message of the refusal of the zone of `files`, and the scene that it names.
fn refused(files: &[(AssetId, &str, &str)]) -> (String, String) {
    match library(files).resolve(world().registry(), ZONE) {
        Err(SceneError::File { scene, error }) => (scene, error.to_string()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_level_of_several_files_is_one_scene_whose_files_are_written_back_as_they_were() {
    let mut scenes = zone();
    let (mut world, root) = spawned(&mut scenes);
    let children: Vec<String> = world
        .children(root)
        .map(|child| world.persistent_id(child).expect("named").to_string())
        .collect();
    assert_eq!(
        children,
        ["zone/wall", "zone/lever", "zone/torch", "zone/door"],
        "the level's own entities, then each part's: no file is in an identity"
    );
    let door = |world: &World, id: &str| world.get::<Opens>(entity(world, id)).map(|it| it.door);
    assert_eq!(
        door(&world, "zone/lever"),
        Some(entity(&world, "zone/door"))
    );
    assert_eq!(
        door(&world, "zone/torch/post"),
        Some(entity(&world, "zone/gate/light"))
    );
    let written = world.write_scene(root).expect("written");
    assert!(written.left_out.is_empty(), "{:?}", written.left_out);
    assert_eq!(texts(&written), [ZONE_FILE, NORTH_FILE, SOUTH_FILE]);
    let scene = scenes.resolve(world.registry(), ZONE).expect("resolved");
    assert_eq!(scene.parts().collect::<Vec<_>>(), [NORTH, SOUTH]);
}

#[test]
fn a_change_touches_the_lines_of_its_entity_alone() {
    let mut scenes = zone();
    let (mut world, root) = spawned(&mut scenes);
    let lever = entity(&world, "zone/lever");
    world.insert(
        lever,
        Transform::from_translation(slime_world::glam::DVec3::new(2.0, 0.0, 0.0)),
    );
    let written = world.write_scene(root).expect("written");
    let [zone, north, south] = texts(&written);
    assert_eq!((zone, south), (ZONE_FILE, SOUTH_FILE));
    assert_eq!(
        north,
        NORTH_FILE.replace(
            "\"test::Opens\" = { door = \"door\" }\n",
            "\n[entities.lever.components.Transform]\n\
             translation = { x = 2.0, y = 0.0, z = 0.0 }\n\n\
             [entities.lever.components.\"test::Opens\"]\ndoor = \"door\"\n"
        )
    );
}

#[test]
fn an_entity_goes_to_the_file_of_its_parent_and_keeps_its_identity() {
    let mut scenes = zone();
    let (mut world, root) = spawned(&mut scenes);
    let (gate, door) = (entity(&world, "zone/gate"), entity(&world, "zone/door"));
    world.set_parent(gate, Some(door)).expect("alive");
    let made = world
        .spawn_as(&"zone/hinge".parse().expect("an identity"))
        .expect("free");
    world.set_parent(made, Some(gate)).expect("alive");
    let written = world.write_scene(root).expect("written");
    let [zone, north, south] = texts(&written);
    assert_eq!(north, NORTH_FILE);
    assert_eq!(
        zone,
        ZONE_FILE
            .replace(
                "lamp = { id = \"00000000-0000-0000-0000-000000000002\", path = \"lamp.scene\" }\n",
                ""
            )
            .split("\n[entities.gate]")
            .next()
            .expect("the start"),
    );
    for kept in [
        "lamp = { id = \"00000000-0000-0000-0000-000000000002\" }",
        "[entities.gate]\nprefab = \"lamp\"\nparent = \"door\"\n",
        "[entities.gate.changed.light.Light]\nPoint = { intensity = 10.0 }\n",
        "[entities.hinge]\nparent = \"gate\"\n",
    ] {
        assert!(south.contains(kept), "{kept} in {south}");
    }
    let mut again = library(&[
        (LAMP, "lamp", LAMP_FILE),
        (ZONE, "zone", zone),
        (NORTH, "north", north),
        (SOUTH, "south", south),
    ]);
    let (reread, _) = spawned(&mut again);
    assert_eq!(world.first_difference(&reread), None);
}

#[test]
fn an_entity_given_another_parent_keeps_the_place_of_its_lines() {
    let text = "layout = 2\n\n[entities.yard]\n\n[entities.wall]\n\n[entities.fence]\n\n\
                [entities.\"post 1\"]\nparent = \"fence\"\n\n[entities.\"post 2\"]\n\
                parent = \"fence\"\n\n[entities.gate]\n";
    let mut scenes = library(&[(ZONE, "zone", text)]);
    let (mut world, root) = spawned(&mut scenes);
    let (fence, yard) = (entity(&world, "zone/fence"), entity(&world, "zone/yard"));
    world.set_parent(fence, Some(yard)).expect("alive");
    assert_eq!(
        world.write_scene(root).expect("written").text,
        text.replace(
            "[entities.fence]\n",
            "[entities.fence]\nparent = \"yard\"\n"
        )
    );
    // An order that the lines must say moves the lines of what changed place.
    let post = entity(&world, "zone/post 1");
    world.set_parent(post, None).expect("alive");
    world.set_parent(post, Some(fence)).expect("alive");
    let written = world.write_scene(root).expect("written").text;
    assert_eq!(
        written,
        "layout = 2\n\n[entities.yard]\n\n[entities.wall]\n\n[entities.fence]\nparent = \"yard\"\n\n\
         [entities.\"post 2\"]\nparent = \"fence\"\n\n[entities.\"post 1\"]\nparent = \"fence\"\n\n\
         [entities.gate]\n"
    );
}

#[test]
fn a_prefab_made_of_a_part_of_a_level_is_one_file() {
    let mut scenes = zone();
    let (mut world, _) = spawned(&mut scenes);
    let door = entity(&world, "zone/door");
    let written = world.write_scene(door).expect("written");
    assert!(written.parts.is_empty());
    assert!(
        written.text.contains("[entities.handle]"),
        "{}",
        written.text
    );
    assert!(
        written
            .text
            .contains("[root]\nversions = { \"test::Door\" = 2 }\n"),
        "{}",
        written.text
    );
}

#[test]
fn a_level_whose_files_do_not_hold_together_is_refused_with_the_file_at_fault() {
    let files = |zone: &str, north: &str, south: &str| {
        refused(&[
            (LAMP, "lamp", LAMP_FILE),
            (ZONE, "zone", zone),
            (NORTH, "north", north),
            (SOUTH, "south", south),
        ])
    };
    let says = |(scene, error): (String, String), at: &str, said: &str| {
        assert_eq!(scene, at, "{error}");
        assert!(error.contains(said), "{error}");
    };
    let twice = format!("{NORTH_FILE}\n[entities.door]\n");
    says(
        files(ZONE_FILE, &twice, SOUTH_FILE),
        "south",
        "`north` holds an entity `door` already",
    );
    let across = format!("{NORTH_FILE}\n[entities.hook]\nparent = \"handle\"\n");
    says(
        files(ZONE_FILE, &across, SOUTH_FILE),
        "north",
        "`handle` is in `south`",
    );
    let placed = format!("{ZONE_FILE}\n[entities.copy]\nprefab = \"north\"\n");
    says(
        files(&placed, NORTH_FILE, SOUTH_FILE),
        "zone",
        "`north` is a part of this level",
    );
    let rooted = format!("{NORTH_FILE}\n[root.components]\nName = \"north\"\n");
    says(
        files(ZONE_FILE, &rooted, SOUTH_FILE),
        "north",
        "whose entities alone it holds",
    );
    let same = ZONE_FILE.replace("scene = \"south\"", "scene = \"north\"");
    says(
        files(&same, NORTH_FILE, SOUTH_FILE),
        "zone",
        "the part `north` is the same scene file",
    );
    let own = ZONE_FILE.replace("000000000005", "000000000003");
    says(
        files(&own, NORTH_FILE, SOUTH_FILE),
        "zone",
        "whose entities alone it holds",
    );
    let nowhere = NORTH_FILE.replace("\"door\" }", "\"doors\" }");
    says(
        files(ZONE_FILE, &nowhere, SOUTH_FILE),
        "north",
        "no entity is named `doors`",
    );
    let top = format!("\"$versions\" = {{ \"test::Door\" = 2 }}\n{SOUTH_FILE}");
    says(
        files(ZONE_FILE, NORTH_FILE, &top),
        "south",
        "the versions of its types in its entities",
    );
    match library(&[(LAMP, "lamp", LAMP_FILE), (ZONE, "zone", ZONE_FILE)])
        .resolve(world().registry(), ZONE)
    {
        Err(SceneError::Missing { id, placed_by }) => {
            assert_eq!((id, placed_by.as_deref()), (NORTH, Some("zone")));
        }
        other => panic!("{other:?}"),
    }
    let mut scenes = zone();
    scenes.insert_cooked(
        NORTH,
        CookedScene {
            name: "north".to_owned(),
            nodes: Vec::new(),
        },
    );
    match scenes.resolve(world().registry(), ZONE) {
        Err(SceneError::File { scene, error }) => {
            assert_eq!(scene, "zone");
            assert!(error.to_string().contains("a glTF scene"), "{error}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn values_that_two_branches_wrote_at_two_versions_of_a_type_are_each_read_at_theirs() {
    let merged =
        format!("{SOUTH_FILE}\n[entities.old.components.\"test::Door\"]\nopening = 90.0\n");
    let mut scenes = zone();
    scenes.insert_file(SOUTH, "south", merged);
    let (world, _) = spawned(&mut scenes);
    let opening = |id: &str| world.get::<Door>(entity(&world, id)).map(|it| it.opening);
    assert_eq!(opening("zone/door"), Some(1.5));
    assert_eq!(opening("zone/old"), Some(90.0_f32.to_radians()));
}

/// The zone once the door is renamed, the wall's gate too, and the light of the lamp called a bulb.
fn renamed() -> SceneLibrary {
    let mut scenes = zone();
    scenes.insert_file(
        LAMP,
        "lamp",
        LAMP_FILE
            .replace("[entities.light]", "[entities.bulb]\nformer = [\"light\"]")
            .replace("entities.light.", "entities.bulb."),
    );
    scenes.insert_file(
        SOUTH,
        "south",
        SOUTH_FILE
            .replace(
                "[entities.door]",
                "[entities.portal]\nformer = [\"door\", \"shutter\"]",
            )
            .replace("entities.door.", "entities.portal."),
    );
    scenes.insert_file(
        ZONE,
        "zone",
        ZONE_FILE
            .replace(
                "[entities.gate]\nprefab = \"lamp\"",
                "[entities.sconce]\nprefab = \"lamp\"\nformer = [\"gate\"]",
            )
            .replace("entities.gate.", "entities.sconce."),
    );
    scenes
}

#[test]
fn what_names_an_entity_by_an_identity_that_it_had_finds_it() {
    let mut scenes = renamed();
    let (mut world, root) = spawned(&mut scenes);
    let portal = entity(&world, "zone/portal");
    let door = |id: &str| world.get::<Opens>(entity(&world, id)).map(|it| it.door);
    assert_eq!(door("zone/lever"), Some(portal), "a link");
    assert_eq!(
        door("zone/torch/post"),
        Some(entity(&world, "zone/sconce/bulb")),
        "through a placement and its prefab"
    );
    assert_eq!(world.parent(entity(&world, "zone/handle")), Some(portal));
    let scene = scenes.resolve(world.registry(), ZONE).expect("resolved");
    assert!(scene.set_aside().is_empty(), "{:?}", scene.set_aside());
    let written = world.write_scene(root).expect("written");
    let [zone, north, south] = texts(&written);
    assert!(zone.contains("former = [\"gate\"]\n"), "{zone}");
    assert!(
        zone.contains("[entities.sconce.changed.bulb.Light]"),
        "{zone}"
    );
    assert!(north.contains("{ door = \"portal\" }"), "{north}");
    assert!(north.contains("{ door = \"sconce/bulb\" }"), "{north}");
    assert!(
        north.contains("[entities.torch.removed]\nentities = [\"bulb\"]"),
        "{north}"
    );
    assert!(
        south.contains("[entities.portal]\nformer = [\"door\", \"shutter\"]\n"),
        "{south}"
    );
}

#[test]
fn what_a_run_changed_of_an_entity_follows_it_under_another_identity() {
    let (mut run, _) = spawned(&mut zone());
    let handle = entity(&run, "zone/handle");
    run.insert(entity(&run, "zone/door"), Door { opening: 0.25 });
    run.insert(entity(&run, "zone/gate/light"), Name("dimmed".to_owned()));
    let (door, gate) = (entity(&run, "zone/door"), entity(&run, "zone/gate"));
    run.set_parent(handle, Some(gate)).expect("alive");
    let key = run.spawn();
    run.insert(key, Opens { door });
    let post = entity(&run, "zone/gate/post");
    run.despawn(post);
    let save = run.save(&BTreeMap::new()).expect("saved");

    let mut scenes = renamed();
    let (mut world, _) = spawned(&mut scenes);
    let loaded = world
        .load(&save, &mut scenes, &mut |_, _| {})
        .expect("loaded");
    assert!(loaded.set_aside.is_empty(), "{:?}", loaded.set_aside);
    let portal = entity(&world, "zone/portal");
    assert_eq!(world.get::<Door>(portal), Some(&Door { opening: 0.25 }));
    assert_eq!(
        world.parent(entity(&world, "zone/handle")),
        Some(entity(&world, "zone/sconce"))
    );
    assert_eq!(
        world.get::<Opens>(entity(&world, "created/1")),
        Some(&Opens { door: portal })
    );
    assert!(world.find(&"zone/sconce/post".parse().unwrap()).is_none());
    // Saved again, under the identities that they have now.
    let again = world.save(&BTreeMap::new()).expect("saved");
    assert!(!again.contains("zone/door"), "{again}");
    let (carried, loaded) = run
        .carry(spawned(&mut scenes).0, &mut scenes, &mut |_, _| {})
        .expect("carried");
    assert!(loaded.set_aside.is_empty(), "{:?}", loaded.set_aside);
    assert_eq!(world.first_difference(&carried), None);
}

#[test]
fn an_entity_made_under_a_former_identity_takes_it_and_the_file_is_read_again() {
    let mut scenes = renamed();
    let (mut world, root) = spawned(&mut scenes);
    let door = world
        .spawn_as(&"zone/door".parse().expect("an identity"))
        .expect("no entity has it");
    world.set_parent(door, Some(root)).expect("alive");
    let written = world.write_scene(root).expect("written");
    let reasons: Vec<&str> = written
        .left_out
        .iter()
        .map(|aside| aside.reason.as_str())
        .collect();
    assert!(
        matches!(reasons[..], [reason] if reason.starts_with("its former identity `door` is another")),
        "{reasons:?}"
    );
    let [zone, north, south] = texts(&written);
    assert!(south.contains("former = [\"shutter\"]\n"), "{south}");
    scenes.insert_file(ZONE, "zone", zone);
    scenes.insert_file(NORTH, "north", north);
    scenes.insert_file(SOUTH, "south", south);
    let (reread, _) = spawned(&mut scenes);
    assert_eq!(world.first_difference(&reread), None);
}

#[test]
fn an_entity_moved_into_a_prefab_is_followed_by_its_file() {
    let before = "layout = 2\n\n[entities.lid.components]\nName = \"lid\"\n\n\
                  [entities.string]\nparent = \"lid\"\n\n[entities.string.components]\n\
                  \"test::Opens\" = { door = \"lid\" }\n";
    let after = format!(
        "layout = 2\n\n[assets]\nstall = {{ id = \"{STALL}\" }}\n\n[entities.stall]\n\
         prefab = \"stall\"\n\n[entities.stall.former]\n\"box/lid\" = [\"lid\"]\n\n\
         [entities.string]\nparent = \"stall/box/lid\"\n\n[entities.string.components]\n\
         \"test::Opens\" = {{ door = \"stall/box/lid\" }}\n"
    );
    let boxed = AssetId::from_u128(7);
    let mut scenes = library(&[
        (
            STALL,
            "stall",
            &format!(
                "layout = 2\n\n[assets]\nbox = {{ id = \"{boxed}\" }}\n\n[entities.box]\n\
                 prefab = \"box\"\n"
            ),
        ),
        (
            boxed,
            "box",
            "layout = 2\n\n[entities.lid.components]\nName = \"lid\"\n",
        ),
        (ZONE, "zone", before),
    ]);
    let (mut run, _) = spawned(&mut scenes);
    let lid = entity(&run, "zone/lid");
    run.insert(lid, Door { opening: 0.5 });
    let save = run.save(&BTreeMap::new()).expect("saved");
    scenes.insert_file(ZONE, "zone", after.clone());
    let (mut world, root) = spawned(&mut scenes);
    let loaded = world
        .load(&save, &mut scenes, &mut |_, _| {})
        .expect("loaded");
    assert!(loaded.set_aside.is_empty(), "{:?}", loaded.set_aside);
    let lid = entity(&world, "zone/stall/box/lid");
    assert_eq!(world.get::<Door>(lid), Some(&Door { opening: 0.5 }));
    let (mut world, _) = {
        let _ = (root, world);
        spawned(&mut scenes)
    };
    let root = entity(&world, "zone");
    assert_eq!(world.write_scene(root).expect("written").text, after);
}

#[test]
fn a_former_identity_that_would_mislead_is_refused() {
    let zone = |more: &str| refused(&[(ZONE, "zone", &format!("layout = 2\n\n{more}"))]).1;
    let error = zone("[entities.crate]\nformer = [\"box\"]\n\n[entities.box]\n");
    assert!(
        error.contains("`box` is the former identity of `crate`, and an entity"),
        "{error}"
    );
    let error =
        zone("[entities.crate]\nformer = [\"box\"]\n\n[entities.case]\nformer = [\"box\"]\n");
    assert!(
        error.contains("former identity of `crate` already"),
        "{error}"
    );
    let error = zone("[entities.crate]\nformer = [\"box/\"]\n");
    assert!(error.contains("not a path of IDs"), "{error}");
    let error = zone("[entities.\"..\"]\n");
    assert!(error.contains("names no entity"), "{error}");
    // An override given under both identities of one entity, as a merge of two branches gives.
    let (_, error) = refused(&[
        (
            LAMP,
            "lamp",
            &LAMP_FILE
                .replace("[entities.light]", "[entities.bulb]\nformer = [\"light\"]")
                .replace("entities.light.", "entities.bulb."),
        ),
        (
            ZONE,
            "zone",
            &format!(
                "layout = 2\n\n[assets]\nlamp = {{ id = \"{LAMP}\" }}\n\n[entities.gate]\n\
                 prefab = \"lamp\"\n\n[entities.gate.changed.light.Light.Point]\nintensity = 3.0\n\n\
                 [entities.gate.changed.bulb.Light.Point]\nintensity = 4.0\n"
            ),
        ),
    ]);
    assert!(error.contains("`Light` is given twice"), "{error}");
}

/// The zone's file as layout 1 wrote it, with its author's comments.
const LAYOUT_1: &str = r#"# The zone.
"$versions" = { "test::Door" = 2 }

[assets]
lamp = { id = "00000000-0000-0000-0000-000000000002", path = "lamp.scene" }

[root.components]
Name = "the zone" # shown on the map

[entities]
# By the road.
gate = { prefab = "lamp" }
porch = { prefab = "lamp", parent = "gate/post" }

[entities.door.components]
"test::Door" = { opening = 1.5 }

# Dimmer than the others.
[changed."gate/light".Light.Point]
intensity = 10.0 # candelas

[changed.gate.Transform]
translation = { x = 4.0 }

[added."porch/post"]
# It opens the door.
"test::Opens" = { door = "door" }

[removed]
entities = ["porch/light"]

[removed.components]
"gate/post" = ["Name"] # nameless
"#;

#[test]
fn a_scene_file_of_layout_1_is_read_and_converted_with_its_comments() {
    let new = upgrade_scene("zone", LAYOUT_1)
        .expect("converted")
        .expect("of layout 1");
    assert_eq!(
        new,
        r#"# The zone.
layout = 2

[assets]
lamp = { id = "00000000-0000-0000-0000-000000000002", path = "lamp.scene" }

[root]
versions = { "test::Door" = 2 }
components = { Name = "the zone" } # shown on the map

# By the road.
[entities.gate]
prefab = "lamp"
versions = { "test::Door" = 2 }

[entities.gate.changed.light.Light]
# Dimmer than the others.
Point = { intensity = 10.0 } # candelas

[entities.gate.changed.".".Transform]
translation = { x = 4.0 }

[entities.gate.removed.components]
post = ["Name"] # nameless

[entities.porch]
prefab = "lamp"
parent = "gate/post"
versions = { "test::Door" = 2 }

[entities.porch.added.post]
# It opens the door.
"test::Opens" = { door = "door" }

[entities.porch.removed]
entities = ["light"]

[entities.door]
versions = { "test::Door" = 2 }

[entities.door.components]
"test::Door" = { opening = 1.5 }
"#
    );
    assert_eq!(upgrade_scene("zone", &new).expect("read"), None);
    let world_of = |text: &str| {
        spawned(&mut library(&[
            (LAMP, "lamp", LAMP_FILE),
            (ZONE, "zone", text),
        ]))
        .0
    };
    let old = world_of(LAYOUT_1);
    assert_eq!(old.first_difference(&world_of(&new)), None);
    assert_eq!(
        old.get::<Door>(entity(&old, "zone/door")),
        Some(&Door { opening: 1.5 }),
        "read at the version that its top says"
    );
    for (wrong, says) in [
        ("[changed.gate.Name]\n", "places nothing"),
        ("[entities]\n[changed.gate.Name]\n", "no placement `gate`"),
        (
            "[entities.gate]\n\n[changed.gate.Name]\n",
            "not a placement",
        ),
        ("layout = 3\n", "layout 3"),
        ("layout = \"2\"\n", "is a number"),
        ("[removed]\nentity = []\n[entities]\n", "a list of paths"),
        ("changed = 3\n[entities]\n", "is a table"),
        ("[entities\n", "TOML"),
    ] {
        let error = upgrade_scene("zone", wrong).expect_err(wrong).to_string();
        assert!(error.contains(says), "{wrong}: {error}");
    }
}
