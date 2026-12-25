//! A level of several files in the editor's core: opened whole, changed, cut, saved and recovered
//! (`docs/adr/0362-levels-of-several-files.md`,
//! `docs/adr/0383-a-level-of-several-files-saved-whole-through-a-record-beside-it.md`).

use std::fs;
use std::path::PathBuf;

use slime_assets::AssetId;
use slime_editor::{EditError, Editor, Signature};
use slime_files::HeldFile;
use slime_world::{Command, PersistentId, SceneLibrary, World};

/// The yard: a well of its own, a gate and a lamp in the north, a pond in the south. The north was
/// written by hand, in another way than the engine's.
const FILES: [(&str, u128, &str); 3] = [
    (
        "yard.scene",
        1,
        r#"# The yard.

layout = 2

[assets]
north = { id = "00000000-0000-0000-0000-000000000002", path = "parts/north.scene" }
south = { id = "00000000-0000-0000-0000-000000000003", path = "south.scene" }

[parts.north]
scene = "north"

[parts.south]
scene = "south"

# Deep.
[entities.well]
components = { Name = "well" }
"#,
    ),
    (
        "parts/north.scene",
        2,
        r#"# The north, by hand.
layout = 2
[entities]
gate = { components = { Name = 'gate' } } # oak
# It flickers.
lamp = { components = { Name = 'lamp' } }
"#,
    ),
    (
        "south.scene",
        3,
        "layout = 2\n\n# Cold.\n[entities.pond]\ncomponents = { Name = \"pond\" }\n",
    ),
];

/// A directory of the test's own, which holds the yard's files and their metadata.
struct Yard {
    directory: PathBuf,
}

impl Yard {
    fn new(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("slime-editor-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(directory.join("parts")).expect("a directory of the test's own");
        for (file, id, text) in FILES {
            fs::write(directory.join(file), text).expect("written");
            let id = slime_cook::metadata::write(AssetId::from_u128(id));
            fs::write(directory.join(format!("{file}.meta")), id).expect("written");
        }
        Self { directory }
    }

    fn at(&self, file: &str) -> PathBuf {
        self.directory.join(file)
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.at(file)).unwrap_or_else(|error| panic!("{file}: {error}"))
    }

    /// Whether the file `file` holds what it did as the test started.
    fn untouched(&self, file: &str) -> bool {
        FILES
            .iter()
            .any(|(name, _, text)| *name == file && self.read(file) == *text)
    }

    /// The names of the files of the directory and its parts', sorted, but the journal's.
    fn names(&self) -> Vec<String> {
        let mut files = Vec::new();
        for directory in [self.directory.clone(), self.at("parts")] {
            for entry in fs::read_dir(directory).expect("listed") {
                let path = entry.expect("an entry").path();
                if path.is_file() && !path.to_string_lossy().contains("journal") {
                    let name = path.strip_prefix(&self.directory).expect("within");
                    files.push(name.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        files.sort();
        files
    }

    fn open(&self) -> (World, Editor) {
        self.try_open().expect("opened")
    }

    fn try_open(&self) -> Result<(World, Editor), EditError> {
        let mut world = World::new();
        let file = self.at("yard.scene");
        let editor = Editor::open(&mut world, SceneLibrary::new(), &file, "yard")?;
        Ok((world, editor))
    }

    /// The yard opened with a journal kept in `journal`.
    fn journaled(&self) -> (World, Editor) {
        let (world, mut editor) = self.open();
        let held = HeldFile::hold(self.at("journal")).expect("held");
        editor.keep_journal(&world, held).expect("kept");
        (world, editor)
    }

    /// An editor recovered from the journal, which goes on with it.
    fn recover(&self) -> Result<(World, Editor), EditError> {
        let mut world = World::new();
        let journal = self.read("journal");
        let held = HeldFile::hold(self.at("journal")).expect("held");
        let (scenes, file) = (SceneLibrary::new(), self.at("yard.scene"));
        let editor = Editor::recover(&mut world, scenes, &file, "yard", &journal, Some(held))?;
        Ok((world, editor))
    }

    fn cook(&self) -> Result<(), String> {
        let cooked = self.directory.with_extension("cooked");
        let _ = fs::remove_dir_all(&cooked);
        let done = slime_cook::cook(&self.directory, &cooked);
        let _ = fs::remove_dir_all(&cooked);
        done.map(drop).map_err(|error| error.to_string())
    }
}

impl Drop for Yard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.directory);
    }
}

fn id(text: &str) -> PersistentId {
    text.parse().expect("an identity")
}

fn step(world: &mut World, editor: &mut Editor, commands: Vec<Command>) {
    editor
        .apply(world, Signature::person(), "A step", commands, None)
        .expect("made");
}

fn undo(world: &mut World, editor: &mut Editor) {
    assert!(editor.undo(world, Signature::person()).expect("undone"));
}

fn redo(world: &mut World, editor: &mut Editor) {
    assert!(editor.redo(world, Signature::person()).expect("done again"));
}

fn to_file(entity: &str, file: &str) -> Command {
    Command::Reparent {
        entity: id(entity),
        parent: Some(id("yard")),
        rank: None,
        file: Some(file.to_owned()),
    }
}

fn rename(world: &mut World, editor: &mut Editor, entity: &str, name: &str) {
    let text = format!(
        "[SetProperty]\nentity = \"{entity}\"\ncomponent = \"Name\"\npath = \"0\"\n\
         value = \"{name}\"\n"
    );
    editor
        .apply_text(world, Signature::person(), "Rename", &[&text], None)
        .expect("made");
}

fn new_part(world: &mut World, editor: &mut Editor, part: &str) {
    let command = editor.new_part(world, part).expect("a file it can have");
    step(world, editor, vec![command]);
}

/// The level as the editor would write it: the text of each file.
fn texts(world: &mut World, editor: &Editor) -> Vec<String> {
    let texts = editor.texts(world).expect("written");
    texts.into_iter().map(|(_, text)| text).collect()
}

fn names(files: &[PathBuf], yard: &Yard) -> Vec<String> {
    let within = |file: &PathBuf| {
        let file = file.strip_prefix(&yard.directory).expect("within");
        file.to_string_lossy().replace('\\', "/")
    };
    files.iter().map(within).collect()
}

#[test]
fn a_level_opens_whole_and_a_save_writes_the_files_that_changed_alone() {
    let yard = Yard::new("whole");
    let (mut world, mut editor) = yard.open();
    assert_eq!(
        names(&editor.files(&world), &yard),
        ["yard.scene", "parts/north.scene", "south.scene"]
    );
    for entity in ["yard/well", "yard/gate", "yard/lamp", "yard/pond"] {
        assert!(world.find(&id(entity)).is_some(), "{entity}");
    }
    // Nothing changed: nothing is written, whatever way each file is written in.
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(saved.files, [""; 0].map(PathBuf::from));
    assert!(FILES.iter().all(|(file, ..)| yard.untouched(file)));

    rename(&mut world, &mut editor, "yard/pond", "deep pond");
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(names(&saved.files, &yard), ["south.scene"]);
    assert_eq!(
        yard.read("south.scene"),
        "layout = 2\n\n# Cold.\n[entities.pond]\ncomponents = { Name = \"deep pond\" }\n"
    );
    assert!(yard.untouched("yard.scene") && yard.untouched("parts/north.scene"));
    assert_eq!(yard.names().len(), 6, "no record stays: {:?}", yard.names());
}

#[test]
fn an_entity_moved_to_another_file_goes_there_with_its_comments_and_comes_back() {
    let yard = Yard::new("moved");
    let (mut world, mut editor) = yard.open();
    step(&mut world, &mut editor, vec![to_file("yard/lamp", "south")]);
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(
        names(&saved.files, &yard),
        ["parts/north.scene", "south.scene"]
    );
    assert!(yard.untouched("yard.scene"));
    assert_eq!(
        yard.read("south.scene"),
        "layout = 2\n\n# Cold.\n[entities.pond]\ncomponents = { Name = \"pond\" }\n\n\
         # It flickers.\n[entities.lamp]\ncomponents = { Name = \"lamp\" }\n"
    );
    let north = yard.read("parts/north.scene");
    assert!(north.starts_with("# The north, by hand."), "{north}");
    assert!(
        north.contains("# oak") && !north.contains("flickers"),
        "{north}"
    );
    yard.cook().expect("the cooker takes it");
    undo(&mut world, &mut editor);
    editor.write(&mut world).expect("written");
    let north = yard.read("parts/north.scene");
    assert!(north.contains("# It flickers.\n[entities.lamp]"), "{north}");
    assert!(yard.untouched("south.scene"));
}

#[test]
fn a_file_is_made_by_the_save_and_withdrawn_once_undone() {
    let yard = Yard::new("made");
    let before = yard.names();
    let (mut world, mut editor) = yard.open();
    new_part(&mut world, &mut editor, "west");
    let moves = vec![to_file("yard/well", "west"), to_file("yard/gate", "west")];
    step(&mut world, &mut editor, moves);
    assert_eq!(
        yard.names(),
        before,
        "nothing touches the disk before the save"
    );
    assert_eq!(names(&editor.files(&world), &yard)[3], "west.scene");
    let saved = editor.write(&mut world).expect("written");
    let files = ["yard.scene", "parts/north.scene", "west.scene"];
    assert_eq!(names(&saved.files, &yard), files);
    let west = yard.read("west.scene");
    assert!(west.contains("# Deep.\n[entities.well]"), "{west}");
    assert!(west.contains("[entities.gate] # oak"), "{west}");
    yard.cook().expect("the cooker takes it, its metadata made");
    let (mut again, editor_again) = yard.open();
    assert_eq!(texts(&mut again, &editor_again), texts(&mut world, &editor));
    assert_eq!(world.first_difference(&again), None);

    // Undone, the next save withdraws it, kept aside with its metadata.
    undo(&mut world, &mut editor);
    undo(&mut world, &mut editor);
    editor.write(&mut world).expect("written");
    let kept = ["west.scene.meta.withdrawn", "west.scene.withdrawn"];
    let mut expected = before.clone();
    expected.extend(kept.map(str::to_owned));
    expected.sort();
    assert_eq!(yard.names(), expected);
    assert_eq!(yard.read("west.scene.withdrawn"), west);
    let own = yard.read("yard.scene");
    assert!(
        own.contains("# Deep.\n[entities.well]") && !own.contains("west"),
        "{own}"
    );
    // Done again, it is made again, under the ID that it had.
    let id = yard.read("west.scene.meta.withdrawn");
    redo(&mut world, &mut editor);
    redo(&mut world, &mut editor);
    editor.write(&mut world).expect("written");
    assert_eq!(
        (yard.read("west.scene"), yard.read("west.scene.meta")),
        (west, id)
    );
    yard.cook().expect("the cooker takes it");
}

#[test]
fn a_file_made_that_another_program_changed_is_not_withdrawn() {
    let yard = Yard::new("not-withdrawn");
    let (mut world, mut editor) = yard.open();
    new_part(&mut world, &mut editor, "west");
    editor.write(&mut world).expect("written");
    let theirs = "layout = 2\n\n[entities.theirs]\n";
    fs::write(yard.at("west.scene"), theirs).expect("changed");
    undo(&mut world, &mut editor);
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(names(&saved.apart, &yard), ["west.scene"]);
    assert_eq!(yard.read("west.scene"), theirs);
    assert!(yard.untouched("yard.scene"));
}

#[test]
fn a_level_of_one_file_is_cut_in_parts() {
    let yard = Yard::new("cut");
    let own = "# One.\n\nlayout = 2\n\n[entities.a]\n\n# The second.\n[entities.b]\n";
    fs::write(yard.at("yard.scene"), own).expect("written");
    let (mut world, mut editor) = yard.open();
    assert_eq!(editor.files(&world).len(), 1);
    let part = editor.new_part(&world, "east").expect("a file it can have");
    step(
        &mut world,
        &mut editor,
        vec![part, to_file("yard/b", "east")],
    );
    editor.write(&mut world).expect("written");
    assert!(
        yard.read("yard.scene")
            .starts_with("# One.\n\nlayout = 2\n")
    );
    let east = yard.read("east.scene");
    assert_eq!(east, "layout = 2\n\n# The second.\n[entities.b]\n");
    let (again, _) = yard.open();
    assert_eq!(world.first_difference(&again), None);
    undo(&mut world, &mut editor);
    editor.write(&mut world).expect("written");
    assert_eq!(yard.read("yard.scene"), own);
}

#[test]
fn a_file_that_the_level_cannot_have_is_refused() {
    let yard = Yard::new("refused");
    let (mut world, mut editor) = yard.open();
    fs::write(yard.at("taken.scene"), "").expect("written");
    let taken = editor.new_part(&world, "taken").expect_err("taken");
    assert!(matches!(&taken, EditError::Taken(file) if *file == yard.at("taken.scene")));
    for name in [
        "", ".", "..", "../out", "/etc/x", "a\\b", "c:x", "South", ".hidden", "a/../b",
    ] {
        let error = editor.new_part(&world, name).expect_err(name);
        assert!(
            matches!(error, EditError::Refused { .. }),
            "{name}: {error}"
        );
    }
    // What an agent writes by hand is refused as well, and taking a file out is undoing alone.
    for text in [
        "[AddPart]\nlevel = \"yard\"\npart = \"x\"\npath = \"../x.scene\"\n\
         scene = \"00000000-0000-0000-0000-000000000009\"\n",
        "[AddPart]\nlevel = \"yard\"\npart = \"x\"\npath = \"x.toml\"\n\
         scene = \"00000000-0000-0000-0000-000000000009\"\n",
        "[RemovePart]\nlevel = \"yard\"\npart = \"south\"\n",
    ] {
        let by = Signature::person();
        let refused = editor.apply_text(&mut world, by, "By hand", &[text], None);
        assert!(
            matches!(refused, Err(EditError::Refused { index: 0, .. })),
            "{refused:?}"
        );
    }
    assert_eq!(editor.done().count(), 0);
}

#[test]
fn a_file_changed_apart_stops_the_save_that_writes_it_alone() {
    let yard = Yard::new("apart");
    let (mut world, mut editor) = yard.open();
    rename(&mut world, &mut editor, "yard/pond", "deep pond");
    // The north, which no step changed: the save leaves it, and says so.
    let north = "layout = 2\n\n[entities.gate]\n\n[entities.tower]\n";
    fs::write(yard.at("parts/north.scene"), north).expect("changed");
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(names(&saved.files, &yard), ["south.scene"]);
    assert_eq!(names(&saved.apart, &yard), ["parts/north.scene"]);
    assert_eq!(yard.read("parts/north.scene"), north);
    // Changed so that the level would not read with what is saved: nothing is written.
    let south = yard.read("south.scene");
    fs::write(
        yard.at("parts/north.scene"),
        "layout = 2\n\n[entities.pond]\n",
    )
    .expect("changed");
    rename(&mut world, &mut editor, "yard/pond", "pond again");
    let error = editor.write(&mut world).expect_err("refused");
    assert!(matches!(error, EditError::Disagrees { .. }), "{error}");
    assert_eq!(yard.read("south.scene"), south);
    // A file that a step changed is not written over, nor the others written.
    step(&mut world, &mut editor, vec![to_file("yard/lamp", "south")]);
    let error = editor.write(&mut world).expect_err("refused");
    assert!(
        matches!(&error, EditError::Changed(file) if *file == yard.at("parts/north.scene")),
        "{error}"
    );
    assert_eq!(yard.read("south.scene"), south);
    assert!(editor.unwritten() > 0);
}

/// The record of a save of the yard, as a crash leaves it: `changes`, by the file.
fn record(yard: &Yard, changes: &[(&str, &str)]) {
    let quoted = |text: &str| format!("{text:?}").replace("\\'", "'");
    let files = changes.iter().map(|(file, after)| {
        let before = yard.read(file);
        format!(
            "{{ path = {file:?}, before = {}, after = {} }}",
            quoted(&before),
            quoted(after)
        )
    });
    let files: Vec<String> = files.collect();
    let text = format!("version = 1\nfiles = [{}]\n", files.join(", "));
    fs::write(yard.at("yard.scene.writing"), text).expect("written");
}

#[test]
fn a_save_cut_is_refused_by_the_cooker_and_ended_as_the_level_opens() {
    let yard = Yard::new("ended");
    yard.cook().expect("whole");
    let north = "layout = 2\n\n[entities.gate]\n";
    let south = "layout = 2\n\n[entities.pond]\n\n[entities.lamp]\n";
    record(
        &yard,
        &[("parts/north.scene", north), ("south.scene", south)],
    );
    fs::write(yard.at("south.scene"), south).expect("the first of the two written");
    let refused = yard.cook().expect_err("an entity in two files");
    assert!(
        refused.contains("yard.scene") && refused.contains("editor"),
        "{refused}"
    );
    let (world, _) = yard.open();
    assert_eq!(
        world
            .find(&id("yard/lamp"))
            .and_then(|lamp| world.file_of(lamp)),
        Some("south")
    );
    assert_eq!(
        (yard.read("parts/north.scene"), yard.read("south.scene")),
        (north.into(), south.into())
    );
    assert!(!yard.at("yard.scene.writing").exists());
    yard.cook().expect("whole again");
}

#[test]
fn a_save_that_cannot_be_ended_stops_the_opening_and_says_why() {
    let yard = Yard::new("not-ended");
    record(&yard, &[("south.scene", "layout = 2\n")]);
    fs::write(yard.at("south.scene"), "layout = 2\n\n[entities.theirs]\n").expect("changed");
    let error = yard.try_open().map(drop).expect_err("refused").to_string();
    assert!(
        error.contains("south.scene") && error.contains("yard.scene.writing"),
        "{error}"
    );
    assert!(yard.at("yard.scene.writing").exists());
}

#[test]
fn a_part_whose_file_moved_is_found_by_its_id_and_one_gone_is_named() {
    let yard = Yard::new("found");
    for name in ["south.scene", "south.scene.meta"] {
        fs::rename(yard.at(name), yard.at("parts").join(name)).expect("moved");
    }
    let (world, editor) = yard.open();
    assert_eq!(names(&editor.files(&world), &yard)[2], "parts/south.scene");
    fs::remove_file(yard.at("parts/south.scene.meta")).expect("removed");
    let error = yard.try_open().map(drop).expect_err("refused");
    assert!(
        matches!(&error, EditError::NoPartFile { part, .. } if part == "south"),
        "{error}"
    );
    assert!(error.to_string().contains("south.scene"), "{error}");
}

#[test]
fn a_part_of_an_earlier_layout_is_refused_by_its_name() {
    let yard = Yard::new("earlier");
    fs::write(yard.at("south.scene"), "[entities]\npond = {}\n").expect("written");
    let error = yard.try_open().map(drop).expect_err("refused");
    assert!(
        matches!(&error, EditError::EarlierLayout(file) if *file == yard.at("south.scene")),
        "{error}"
    );
}

#[test]
fn the_level_of_a_part_is_found_among_the_sources() {
    let yard = Yard::new("whose");
    let level = |file: &str| Editor::level_of_part(&yard.directory, &yard.at(file));
    assert_eq!(level("parts/north.scene"), Some(yard.at("yard.scene")));
    assert_eq!(level("yard.scene"), None);
}

#[test]
fn a_journal_plays_again_steps_across_files_and_a_file_made() {
    let yard = Yard::new("journal");
    let (mut world, mut editor) = yard.journaled();
    new_part(&mut world, &mut editor, "west");
    step(&mut world, &mut editor, vec![to_file("yard/lamp", "west")]);
    editor.write(&mut world).expect("written");
    // The file is there: playing the step that added it does not look.
    step(&mut world, &mut editor, vec![to_file("yard/pond", "west")]);
    undo(&mut world, &mut editor);
    rename(&mut world, &mut editor, "yard/gate", "old gate");
    let expected = texts(&mut world, &editor);
    let journal = yard.read("journal");
    drop(editor);
    let (mut again, mut recovered) = yard.recover().expect("recovered");
    assert_eq!(yard.read("journal"), journal);
    assert_eq!(texts(&mut again, &recovered), expected);
    assert_eq!(recovered.unwritten(), 1);
    let saved = recovered.write(&mut again).expect("written");
    assert_eq!(names(&saved.files, &yard), ["parts/north.scene"]);
    for _ in 0..3 {
        undo(&mut again, &mut recovered);
    }
    let texts = texts(&mut again, &recovered);
    assert_eq!((&*texts[0], &*texts[2]), (FILES[0].2, FILES[2].2));
}

#[test]
fn a_save_whose_mark_the_journal_lost_is_known_by_its_files() {
    let yard = Yard::new("mark");
    let (mut world, mut editor) = yard.journaled();
    new_part(&mut world, &mut editor, "west");
    step(&mut world, &mut editor, vec![to_file("yard/lamp", "west")]);
    editor.write(&mut world).expect("written");
    drop(editor);
    let marked = yard.read("journal");
    let unmarked = &marked[..marked.rfind("# written\n").expect("marked")];
    fs::write(yard.at("journal"), unmarked).expect("the mark lost");
    let (_, recovered) = yard.recover().expect("recovered");
    assert_eq!(recovered.unwritten(), 0);
    assert_eq!(yard.read("journal"), marked);
    drop(recovered);
    // A mark that the crash cut in its middle says as much.
    fs::write(yard.at("journal"), &marked[..marked.len() - 20]).expect("cut");
    let mut world = World::new();
    let (file, text) = (yard.at("yard.scene"), yard.read("journal"));
    let recovered = Editor::recover(&mut world, SceneLibrary::new(), &file, "yard", &text, None);
    assert_eq!(recovered.expect("recovered").unwritten(), 0);
}

#[test]
fn a_recovery_takes_the_text_that_the_last_mark_says_whoever_would_write_it_otherwise() {
    let yard = Yard::new("fingerprint");
    let (mut world, mut editor) = yard.journaled();
    rename(&mut world, &mut editor, "yard/pond", "deep pond");
    editor.write(&mut world).expect("written");
    rename(&mut world, &mut editor, "yard/gate", "old gate");
    drop(editor);
    // As an earlier version of the engine would have written the south, and said so.
    let written = yard.read("south.scene");
    let earlier = "layout = 2\n[entities]\npond = { components = { Name = \"deep pond\" } }\n";
    fs::write(yard.at("south.scene"), earlier).expect("written");
    let journal = yard.read("journal").replace(
        &slime_cook::ids::fingerprint(written.as_bytes()),
        &slime_cook::ids::fingerprint(earlier.as_bytes()),
    );
    fs::write(yard.at("journal"), journal).expect("written");
    let (mut world, mut editor) = yard.recover().expect("recovered");
    editor.write(&mut world).expect("written");
    assert_eq!(
        yard.read("south.scene"),
        earlier,
        "no step changed it since"
    );
}

#[test]
fn a_recovery_refuses_a_file_changed_apart_that_a_step_changed_and_leaves_the_others() {
    let yard = Yard::new("recovered-apart");
    let (mut world, mut editor) = yard.journaled();
    rename(&mut world, &mut editor, "yard/pond", "deep pond");
    drop(editor);
    let north = "layout = 2\n\n[entities.gate]\n\n[entities.tower]\n";
    fs::write(yard.at("parts/north.scene"), north).expect("changed");
    let (mut world, mut editor) = yard.recover().expect("recovered");
    let saved = editor.write(&mut world).expect("written");
    assert_eq!(names(&saved.apart, &yard), ["parts/north.scene"]);
    assert_eq!(yard.read("parts/north.scene"), north);
    rename(&mut world, &mut editor, "yard/pond", "pond again");
    drop(editor);
    fs::write(yard.at("south.scene"), FILES[2].2).expect("changed");
    let error = yard.recover().map(drop).expect_err("refused");
    assert!(
        matches!(&error, EditError::Changed(file) if *file == yard.at("south.scene")),
        "{error}"
    );
}

/// A file that the system refuses to write waits, the save made; it is written by the next save.
#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_written_waits_for_the_next_save() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    let set = |path: &Path, mode| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("set");
    };
    let yard = Yard::new("waits");
    let (mut world, mut editor) = yard.journaled();
    step(&mut world, &mut editor, vec![to_file("yard/lamp", "south")]);
    // No file beside the north can be made.
    set(&yard.at("parts"), 0o555);
    let saved = editor.write(&mut world);
    let again = editor.write(&mut world);
    set(&yard.at("parts"), 0o755);
    let saved = saved.expect("made");
    assert_eq!(saved.waiting.len(), 1, "{saved:?}");
    assert_eq!(saved.waiting[0].0, yard.at("parts/north.scene"));
    assert_eq!(editor.unwritten(), 0);
    assert!(yard.untouched("parts/north.scene"));
    assert!(
        matches!(&again, Err(EditError::Io { path, .. }) if *path == yard.at("parts/north.scene"))
    );
    rename(&mut world, &mut editor, "yard/gate", "old gate");
    editor
        .write(&mut world)
        .expect("written, what waited first");
    let north = yard.read("parts/north.scene");
    assert!(
        north.contains("old gate") && !north.contains("lamp"),
        "{north}"
    );
    assert!(!yard.at("yard.scene.writing").exists());
    yard.cook().expect("whole");
}

/// What opening and saving a level costs, in one file and cut in sixteen: `docs/measurements.md`
/// keeps the figures.
#[test]
#[ignore = "a measure by hand, at rest, in a release build"]
fn what_a_level_of_many_files_costs() {
    const FILES: usize = 16;
    let entities = |from: usize, to: usize| -> String {
        let one = |index: usize| {
            format!(
                "[entities.\"post {index}\"]\ncomponents = {{ Name = \"post {index}\", Transform = {{ translation = {{ x = {index}.5, y = 1.0, z = 2.0 }} }} }}\n\n"
            )
        };
        (from..to).map(one).collect()
    };
    for (count, files) in [(1_600, 0), (1_600, FILES), (16_000, 0), (16_000, FILES)] {
        let yard = Yard::new(&format!("cost-{count}-{files}"));
        let mut level = String::from("layout = 2\n\n[assets]\n");
        for file in 0..files {
            let id = AssetId::from_u128(100 + file as u128);
            level += &format!("part{file} = {{ id = \"{id}\", path = \"part{file}.scene\" }}\n");
            let each = count / files;
            let text = format!("layout = 2\n\n{}", entities(file * each, (file + 1) * each));
            fs::write(yard.at(&format!("part{file}.scene")), text).expect("written");
            let metadata = slime_cook::metadata::write(id);
            fs::write(yard.at(&format!("part{file}.scene.meta")), metadata).expect("written");
        }
        for file in 0..files {
            level += &format!("\n[parts.part{file}]\nscene = \"part{file}\"\n");
        }
        level += "\n[entities.well]\n\n";
        if files == 0 {
            level += &entities(0, count);
        }
        fs::write(yard.at("yard.scene"), level).expect("written");
        let mut best = [std::time::Duration::MAX; 5];
        let mut time = |what: usize, work: &mut dyn FnMut()| {
            let started = std::time::Instant::now();
            work();
            best[what] = best[what].min(started.elapsed());
        };
        for run in 0..5 {
            let mut opened = None;
            time(0, &mut || opened = Some(yard.journaled()));
            let (mut world, mut editor) = opened.expect("opened");
            let name = format!("one {run}");
            time(4, &mut || {
                rename(&mut world, &mut editor, "yard/post 1", &name)
            });
            time(1, &mut || drop(editor.write(&mut world).expect("written")));
            let half = |index: usize| format!("yard/post {}", index * count / FILES + 2);
            for index in 0..FILES {
                rename(&mut world, &mut editor, &half(index), &format!("all {run}"));
            }
            time(2, &mut || drop(editor.write(&mut world).expect("written")));
            time(3, &mut || drop(editor.write(&mut world).expect("written")));
        }
        if let Some(each) = count.checked_div(files) {
            let (mut world, mut editor) = yard.open();
            let moved = (0..each).map(|index| to_file(&format!("yard/post {index}"), "part1"));
            let (moved, started) = (moved.collect(), std::time::Instant::now());
            step(&mut world, &mut editor, moved);
            let took = started.elapsed();
            println!("{each} of {count} entities moved to another file: {took:?}");
        }
        println!(
            "{count} entities, {files} parts: opened {:?}, one changed {:?}, sixteen changed {:?}, none {:?}, a step {:?}",
            best[0], best[1], best[2], best[3], best[4]
        );
    }
}
