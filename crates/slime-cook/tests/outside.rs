//! A kind of asset added from outside the engine's crates, as a game or another crate adds one: its
//! name, its importer and its reader are all in this file, and nothing of the engine names it. It is
//! cooked, listed, placed in a scene file's table and loaded as the engine's kinds are
//! (`docs/adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md`).

use std::fs;
use std::path::{Path, PathBuf};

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

/// A directory of sources, a chime and a scene file whose table names it, and where they are cooked.
fn sources(name: &str) -> (PathBuf, PathBuf) {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("slime-cook-outside")
        .join(name);
    if directory.exists() {
        fs::remove_dir_all(&directory).expect("the test's old directory can be removed");
    }
    let root = directory.join("sources");
    fs::create_dir_all(&root).expect("the directory can be created");
    source(&root, "bell.chime", BELL, "c e g\n");
    source(
        &root,
        "yard.scene",
        YARD,
        &format!("[assets]\nbell = {{ id = \"{BELL}\", path = \"bell.chime\" }}\n"),
    );
    (root, directory.join("cooked"))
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
/// file that names it.
#[test]
fn a_cooker_without_the_importer_leaves_its_sources_alone() {
    let (root, output) = sources("engine");
    let result = slime_cook::scan(&root, Mode::Check).expect("scanned");
    let source = root.join("bell.chime");
    assert_eq!(result.problems, [Problem::NoImporter { source }]);
    let error = cook(&root, &output).expect_err("refused").to_string();
    assert!(
        error.contains("yard.scene: line 2: the asset `bell`"),
        "{error}"
    );
}

#[test]
#[should_panic(expected = "files `.chime` have an importer already")]
fn two_importers_of_one_extension_are_refused() {
    let _ = cooker(1).with(Chimes { version: 2 });
}
