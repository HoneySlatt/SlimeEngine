//! A kind of asset added from outside the engine's crates, as a game or another crate adds one: its
//! name, its importer and its reader are all in this file, and nothing of the engine names it. It is
//! cooked, listed, placed in a scene file's table and loaded as the engine's kinds are
//! (`docs/adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md`).

use std::fs;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use slime_assets::{AssetId, AssetKind, CookedAssets, CookedError, LoadError};
use slime_cook::{
    CookError, Cooker, Cooking, Importer, Mode, NewAsset, Problem, Source, cook, metadata,
};

/// The kind: a chime, a few notes.
const CHIME: AssetKind = AssetKind::named("outside::chime");

/// What a game reads a chime into.
#[derive(Debug, PartialEq)]
struct Chime {
    notes: Vec<u8>,
}

impl Chime {
    /// A cooked chime starts with these bytes, then holds its notes, then their count.
    const MAGIC: &[u8] = b"CHIM";

    fn to_bytes(&self) -> Vec<u8> {
        [Self::MAGIC, &self.notes, &[self.notes.len() as u8]].concat()
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, CookedError> {
        bytes
            .strip_prefix(Self::MAGIC)
            .and_then(|rest| rest.split_last())
            .filter(|(count, notes)| usize::from(**count) == notes.len())
            .map(|(_, notes)| Self {
                notes: notes.to_vec(),
            })
            .ok_or_else(|| CookedError::Malformed {
                what: CHIME.to_string().into(),
                reason: "it does not hold its notes".to_owned(),
            })
    }
}

/// The importer, of a version of its own: a `.chime` file is a line of notes, `c e g`.
struct Chimes {
    version: u32,
}

impl Importer for Chimes {
    fn extensions(&self) -> &'static [&'static str] {
        &["chime"]
    }

    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
        for source in sources {
            let text = source.text()?;
            let asset = NewAsset {
                id: source.id,
                kind: CHIME,
                extension: "chime",
                version: self.version,
                settings: &[],
                content: text.as_bytes(),
                needs: Vec::new(),
                whole: &|bytes| Chime::from_bytes(bytes).is_ok(),
            };
            cooking.add(source, asset, || {
                let notes: Option<Vec<u8>> = text
                    .split_whitespace()
                    .map(|note| match note.as_bytes() {
                        [note @ b'a'..=b'g'] => Some(*note),
                        _ => None,
                    })
                    .collect();
                let notes = notes.ok_or_else(|| source.refused("line 1: not a note"))?;
                Ok(Chime { notes }.to_bytes())
            })?;
        }
        Ok(())
    }
}

/// The engine's cooker, with the chimes at `version`.
fn cooker(version: u32) -> Cooker {
    Cooker::new().with(Chimes { version })
}

const BELL: AssetId = AssetId::from_u128(0x0001);
const YARD: AssetId = AssetId::from_u128(0x0002);

/// Writes the source `name` of `root` and its metadata file, which gives it `id`.
fn source(root: &Path, name: &str, id: AssetId, text: &str) {
    fs::write(root.join(name), text).expect("the source is written");
    fs::write(root.join(format!("{name}.meta")), metadata::write(id))
        .expect("the metadata file is written");
}

/// An importer of its extensions that cooks each source by a function: one that gets something wrong,
/// or that the engine's must live beside.
struct Each<F>(&'static [&'static str], F);

impl<F: Fn(&Source, &mut Cooking<'_>) -> Result<(), CookError>> Importer for Each<F> {
    fn extensions(&self) -> &'static [&'static str] {
        self.0
    }

    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
        assert!(!sources.is_empty(), "called without a source");
        sources
            .iter()
            .try_for_each(|source| (self.1)(source, cooking))
    }
}

/// An asset of the ID `id`, a chime of one note, to be changed into another.
fn note(id: AssetId) -> NewAsset<'static> {
    NewAsset {
        id,
        kind: CHIME,
        extension: "chime",
        version: 1,
        settings: &[],
        content: b"c",
        needs: Vec::new(),
        whole: &|bytes| Chime::from_bytes(bytes).is_ok(),
    }
}

/// The bytes of the asset of [`note`].
fn note_bytes() -> Result<Vec<u8>, CookError> {
    let notes = b"c".to_vec();
    Ok(Chime { notes }.to_bytes())
}

/// An empty directory of sources for the test `name`, and where they are cooked.
fn directory(name: &str) -> (PathBuf, PathBuf) {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("slime-cook-outside")
        .join(name);
    if directory.exists() {
        fs::remove_dir_all(&directory).expect("the test's old directory can be removed");
    }
    let root = directory.join("sources");
    fs::create_dir_all(&root).expect("the directory can be created");
    (root, directory.join("cooked"))
}

/// A directory of sources, a chime and a scene file whose table names it, and where they are cooked.
fn sources(name: &str) -> (PathBuf, PathBuf) {
    let (root, output) = directory(name);
    source(&root, "bell.chime", BELL, "c e g\n");
    source(
        &root,
        "yard.scene",
        YARD,
        &format!("layout = 2\n[assets]\nbell = {{ id = \"{BELL}\", path = \"bell.chime\" }}\n"),
    );
    (root, output)
}

#[test]
fn a_kind_from_outside_is_cooked_listed_and_loaded() {
    let (root, output) = sources("cooked");
    let cooked = cooker(1).cook(&root, &output).expect("cooked");
    assert_eq!(
        cooked.cooked,
        [BELL, YARD],
        "before the scene that names it"
    );
    assert!(cooked.warnings.is_empty() && cooked.problems.is_empty());

    let assets = CookedAssets::open(&output).expect("opened");
    let listed: Vec<_> = assets
        .manifest()
        .iter()
        .filter(|(_, entry)| entry.kind == CHIME)
        .map(|(id, entry)| (id, entry.source.as_str()))
        .collect();
    assert_eq!(listed, [(BELL, "bell.chime")]);
    assert_eq!(assets.manifest().get(YARD).expect("listed").needs, [BELL]);
    let load = |id| assets.load(id, CHIME, |bytes| Chime::from_bytes(&bytes));
    let notes = b"ceg".to_vec();
    assert_eq!(load(BELL).expect("loaded"), Chime { notes });
    assert!(matches!(load(YARD), Err(LoadError::WrongKind { .. })));
    let file = output.join(&assets.manifest().get(BELL).expect("listed").file);
    let size = fs::metadata(&file).expect("there").len() as usize;
    fs::write(&file, vec![0; size]).expect("damaged");
    assert!(matches!(load(BELL), Err(LoadError::Cooked { path, .. }) if path == file));
}

/// A program that does not know the kind, an older one or one without the crate that holds it, opens
/// the same cooked data, lists the chime by its name, loads the rest, and refuses the chime alone, as
/// of a kind that is not the one asked for, not as damaged.
#[test]
fn a_program_that_does_not_know_a_kind_loads_the_rest_and_refuses_it_alone() {
    let (root, output) = sources("unknown");
    cooker(1).cook(&root, &output).expect("cooked");
    let assets = CookedAssets::open(&output).expect("opened");
    let entry = assets.manifest().get(BELL).expect("listed");
    assert_eq!(entry.kind.name(), "outside::chime");
    assert!(assets.scene_file(YARD).is_ok());
    let error = assets.mesh(BELL).expect_err("not a mesh");
    assert!(matches!(error, LoadError::WrongKind { .. }), "{error:?}");
    assert!(
        error
            .to_string()
            .ends_with("is of the kind `outside::chime`, not `mesh`"),
        "{error}"
    );
}

#[test]
fn what_is_cooked_is_reused_until_its_source_or_its_version_changes_or_it_is_damaged() {
    let (root, output) = sources("again");
    let cooked = |version| cooker(version).cook(&root, &output).expect("cooked").cooked;
    assert_eq!(cooked(1), [BELL, YARD]);
    assert!(cooked(1).is_empty());
    assert_eq!(cooked(2), [BELL], "another version of the importer");
    source(&root, "bell.chime", BELL, "g\n");
    assert_eq!(cooked(2), [BELL], "another source");
    let assets = CookedAssets::open(&output).expect("opened");
    let file = &assets.manifest().get(BELL).expect("listed").file;
    fs::write(output.join(file), "CHIM").expect("cut short");
    assert_eq!(cooked(2), [BELL], "a file cut short");
    source(&root, "bell.chime", BELL, "h\n");
    let error = cooker(2).cook(&root, &output).expect_err("not a note");
    assert!(
        error
            .to_string()
            .ends_with("bell.chime: line 1: not a note"),
        "{error}"
    );
}

/// The engine's cooker alone leaves the chime and its ID as they are, says so, and refuses the scene
/// file that names it, for that reason.
#[test]
fn a_cooker_without_the_importer_leaves_its_sources_alone() {
    let (root, output) = sources("engine");
    let source = root.join("bell.chime");
    let unread = [Problem::NoImporter { source, id: BELL }];
    let result = slime_cook::scan(&root, Mode::Check).expect("scanned");
    assert_eq!(result.problems, unread);
    let error = cook(&root, &output).expect_err("refused").to_string();
    assert!(
        error.contains("yard.scene: line 3: the asset `bell`")
            && error.ends_with("is of `bell.chime`, for which this cooker has no importer"),
        "{error}"
    );
    fs::remove_file(root.join("yard.scene")).expect("removed");
    fs::remove_file(root.join("yard.scene.meta")).expect("removed");
    assert_eq!(cook(&root, &output).expect("cooked").problems, unread);
}

/// What an importer written in good faith gets wrong would lose an asset, give one the bytes of
/// another, or make cooked data that no program opens: the cook refuses it, by its source, and leaves
/// the manifest of the cook before.
#[test]
fn what_an_importer_gets_wrong_is_refused_rather_than_lost() {
    let (root, output) = sources("wrong");
    cooker(1).cook(&root, &output).expect("cooked");
    let manifest = || fs::read(output.join("manifest")).expect("read");
    let before = manifest();
    let (second, nowhere) = (AssetId::from_u128(0x0003), AssetId::from_u128(0x0004));
    for (what, first, other) in [
        (
            "which one of the kind `outside::chime`, of `bell.chime`, has already",
            note(BELL),
            NewAsset {
                settings: &[1],
                ..note(BELL)
            },
        ),
        (
            "do not tell apart, the second 00000000-0000-0000-0000-000000000003",
            note(BELL),
            note(second),
        ),
        (
            "the extension `a chime`",
            note(BELL),
            NewAsset {
                extension: "a chime",
                ..note(second)
            },
        ),
        (
            "needs the asset 00000000-0000-0000-0000-000000000004, which is not one that the \
             sources make",
            note(BELL),
            NewAsset {
                settings: &[1],
                needs: vec![BELL, nowhere],
                ..note(second)
            },
        ),
    ] {
        let assets = std::cell::RefCell::new(vec![other, first]);
        let wrong = Each(
            &["chime"],
            move |source: &Source, cooking: &mut Cooking<'_>| {
                while let Some(asset) = assets.borrow_mut().pop() {
                    cooking.add(source, asset, note_bytes)?;
                }
                Ok(())
            },
        );
        let error = Cooker::new().with(wrong).cook(&root, &output);
        let error = error.expect_err(what).to_string();
        assert!(
            error.contains("bell.chime: ") && error.contains(what),
            "{error}"
        );
        assert_eq!(manifest(), before, "{what}");
    }
}

/// A file is of the importer that has the longest of the extensions that its name ends with: an image
/// of another importer's gives no texture, and a glTF file that names it is refused, rather than
/// cooked into a material whose texture is something else.
#[test]
fn an_image_of_another_importer_is_no_texture() {
    let (root, output) = directory("atlas");
    source(&root, "leaves.atlas.png", BELL, "not read as an image");
    let atlases = || {
        Each(
            &["atlas.png"],
            |source: &Source, cooking: &mut Cooking<'_>| {
                cooking.add(source, note(source.id), note_bytes)
            },
        )
    };
    let cooker = Cooker::new().with(atlases());
    assert_eq!(cooker.cook(&root, &output).expect("cooked").cooked, [BELL]);
    source(
        &root,
        "tree.gltf",
        YARD,
        r#"{ "asset": { "version": "2.0" }, "images": [{ "uri": "leaves.atlas.png" }],
            "textures": [{ "source": 0 }],
            "materials": [{ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 } } }] }"#,
    );
    let error = cooker
        .cook(&root, &output)
        .expect_err("refused")
        .to_string();
    assert!(
        error.contains("tree.gltf") && error.contains("the file `leaves.atlas.png`, which is not"),
        "{error}"
    );
}

/// An importer without a source is not called, as [`Each`] checks, and a scene file may name what any
/// importer makes, a document of the interface's too.
#[test]
fn a_scene_file_names_an_asset_of_any_importer() {
    let (root, output) = directory("any");
    source(&root, "dark.theme.kdl", BELL, "color {\n}\n");
    source(
        &root,
        "yard.scene",
        YARD,
        &format!("layout = 2\n[assets]\ndark = {{ id = \"{BELL}\", path = \"dark.theme.kdl\" }}\n"),
    );
    let unused = Each(&["chime"], |_: &Source, _: &mut Cooking<'_>| Ok(()));
    let cooked = Cooker::new().with(unused).cook(&root, &output);
    assert_eq!(cooked.expect("cooked").cooked, [BELL, YARD]);
}

#[test]
fn the_watch_cooks_the_sources_of_an_importer_from_outside() {
    let (root, output) = sources("watch");
    let (sender, results) = mpsc::channel();
    let watched = thread::spawn({
        let (root, output) = (root.clone(), output.clone());
        move || {
            let mut cooks = 0;
            cooker(1).watch(&root, &output, |result| {
                sender.send(result).expect("the test hears");
                cooks += 1;
                if cooks == 2 {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })
        }
    });
    let cooked = || {
        let result = results.recv_timeout(Duration::from_secs(60));
        result
            .expect("a cook within a minute")
            .expect("cooked")
            .cooked
    };
    assert_eq!(cooked(), [BELL, YARD]);
    // Longer, so that the change shows in more than the time of change.
    source(&root, "bell.chime", BELL, "c e g a\n");
    assert_eq!(cooked(), [BELL]);
    let ended = watched.join().expect("the watch does not panic");
    ended.expect("the sources are read");
}

#[test]
fn an_extension_that_the_cooker_has_or_that_no_file_can_have_is_refused() {
    let no_op = |_: &Source, _: &mut Cooking<'_>| Ok(());
    for (extensions, said) in [
        (&["chime"], "files `.chime` have an importer already"),
        (&["PNG"], "files `.PNG` have an importer already"),
        (&["meta"], "or hold metadata"),
        (&[".bell"], "without its first dot"),
        (&[""], "without its first dot"),
    ] {
        let with = || cooker(1).with(Each(extensions, no_op));
        let panic = catch_unwind(AssertUnwindSafe(with)).err().expect(said);
        let message = panic.downcast_ref::<String>().expect("a message");
        assert!(message.contains(said), "{message}");
    }
}
