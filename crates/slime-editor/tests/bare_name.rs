//! A level opened by its name alone, from its directory: alone in its program, since it changes the
//! directory that the program is in.

use std::fs;
use std::path::Path;

use slime_assets::AssetId;
use slime_editor::{Editor, Signature};
use slime_world::{Command, PersistentId, SceneLibrary, World};

#[test]
fn a_level_opened_by_its_name_alone_is_saved_and_opened_again() {
    let directory = std::env::temp_dir().join(format!("slime-editor-bare-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(directory.join("parts")).expect("a directory of the test's own");
    let level = "layout = 2\n\n[assets]\n\
                 north = { id = \"00000000-0000-0000-0000-000000000002\", path = \"parts/north.scene\" }\n\
                 south = { id = \"00000000-0000-0000-0000-000000000003\", path = \"moved/south.scene\" }\n\n\
                 [parts.north]\nscene = \"north\"\n\n[parts.south]\nscene = \"south\"\n\n\
                 [entities.well]\n";
    for (id, file, text) in [
        (1, "yard.scene", level),
        (2, "parts/north.scene", "layout = 2\n\n[entities.lamp]\n"),
        // Not where the level says: found by its ID.
        (3, "south.scene", "layout = 2\n\n[entities.pond]\n"),
    ] {
        fs::write(directory.join(file), text).expect("written");
        let id = slime_cook::metadata::write(AssetId::from_u128(id));
        fs::write(directory.join(format!("{file}.meta")), id).expect("written");
    }
    std::env::set_current_dir(&directory).expect("there");
    for (level, file) in [("yard.scene", "south"), ("./yard.scene", "north")] {
        let level = Path::new(level);
        let open = || {
            let mut world = World::new();
            let editor = Editor::open(&mut world, SceneLibrary::new(), level, "yard");
            (world, editor.expect("opened"))
        };
        let (mut world, mut editor) = open();
        let moved = Command::Reparent {
            entity: PersistentId::new(["yard", "lamp"]),
            parent: Some(PersistentId::new(["yard"])),
            rank: None,
            file: Some(file.to_owned()),
        };
        editor
            .apply(&mut world, Signature::person(), "Move", vec![moved], None)
            .expect("moved");
        let saved = editor.write(&mut world).expect("saved");
        assert_eq!(
            (saved.files.len(), saved.waiting.len()),
            (2, 0),
            "{saved:?}"
        );
        let (world, _) = open();
        let lamp = world.find(&PersistentId::new(["yard", "lamp"]));
        assert_eq!(world.file_of(lamp.expect("alive")), Some(file));
    }
    let of = Editor::level_of_part(None, Path::new("south.scene"));
    std::env::set_current_dir(std::env::temp_dir()).expect("left");
    let _ = fs::remove_dir_all(&directory);
    assert!(of.is_some_and(|level| level.ends_with("yard.scene")));
}
