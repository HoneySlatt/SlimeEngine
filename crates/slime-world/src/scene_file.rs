//! Scene files read and resolved: their layout, the prefabs that they place, and the overrides that
//! they write for them (`docs/adr/0089-scenes-and-prefabs.md`).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::Arc;

use slime_assets::AssetId;
use slime_reflect::{Problem, Reflect, Registry, Value};
use slime_serialize::{Document, Mode, ReadError, References};

use crate::components::Name;
use crate::document::{ADDED, CHANGED, REMOVED, SetAside};
use crate::library::{
    AssetName, EntryFacts, FINGERPRINT_START, MAX_NESTING, NO_RECORD, Overrides, PartFile,
    Placement, Record, Resolved, ResolvedScene, SceneError, SceneFile, SceneLibrary, entity_count,
    fingerprint, size,
};
use crate::scene_upgrade;
use crate::transform::Transform;

/// The version of a document's layout: of a scene file's, past 1 only, and of a save's.
pub(crate) const LAYOUT: &str = "layout";
/// The assets that the file names, by their short names.
pub(crate) const ASSETS: &str = "assets";
/// The scene's root.
pub(crate) const ROOT: &str = "root";
/// The entities that the file makes, and its placements, by their IDs.
pub(crate) const ENTITIES: &str = "entities";
/// An entity's parent.
pub(crate) const PARENT: &str = "parent";
/// The prefab that a placement places, by the short name of its asset.
pub(crate) const PREFAB: &str = "prefab";
/// An entity's components, by their types' names.
pub(crate) const COMPONENTS: &str = "components";
/// An asset's ID.
pub(crate) const ID: &str = "id";
/// Where an asset's source was when the file was written.
pub(crate) const PATH: &str = "path";
/// The entities removed, in [`REMOVED`].
pub(crate) const ENTITIES_REMOVED: &str = "entities";
/// The components removed, in [`REMOVED`].
pub(crate) const COMPONENTS_REMOVED: &str = "components";

/// The parts of a level: the other files that hold its entities.
pub(crate) const PARTS: &str = "parts";
/// The scene file that a part is, by the short name of its asset.
pub(crate) const SCENE: &str = "scene";
/// The versions of the types past version 1 of what an entity's record holds.
pub(crate) const VERSIONS: &str = "versions";
/// The former identities of an entity, or of a placement's entities.
pub(crate) const FORMER: &str = "former";

/// The layout of scene files that this program writes, and the last that it reads.
pub(crate) const LAYOUT_VERSION: u64 = 2;
/// What a reference names the scene's root.
pub(crate) const ROOT_NAME: &str = ".";

/// An entity that a scene file makes, or a placement, as its record says.
struct Entry {
    /// The file that holds it: 0 for the scene's own, then its parts', in their order.
    file: usize,
    id: String,
    parent: Option<String>,
    prefab: Option<AssetId>,
    /// The paths from the scene's root that named it before.
    former: Vec<String>,
    /// For a placement, those that named entities of its prefab before, by their paths from it.
    former_inside: Vec<(String, Vec<String>)>,
}

/// The layout of a scene file: its assets, by their short names and in the order of its table, its
/// parts, and its entities' records.
struct Layout {
    assets: HashMap<String, AssetId>,
    table: Vec<AssetName>,
    parts: Vec<(String, AssetId)>,
    entries: Vec<Entry>,
}

/// The documents of the files that make a scene, its own first, then its parts', each with its
/// scene's name, which its errors say.
struct Files<'a> {
    names: Vec<String>,
    documents: Vec<Document<'a>>,
}

impl Files<'_> {
    /// `error`, of the file at `file`.
    fn error(&self, file: usize, error: ReadError) -> SceneError {
        SceneError::File {
            scene: self.names[file].clone(),
            error,
        }
    }

    /// The error `reason` at `place` of the file at `file`.
    fn invalid(&self, file: usize, place: &[&str], reason: String) -> SceneError {
        let error = self.documents[file].error_at(place, Problem::Invalid(reason));
        self.error(file, error)
    }
}

/// The indices of a scene's records, by their paths from its root, `.` for the root, and the paths
/// that named them before (`docs/adr/0362-levels-of-several-files.md`).
#[derive(Default)]
struct Paths<'a> {
    index: HashMap<String, u32>,
    /// The former paths that the scene's own files say, each with the path that it stands for, which
    /// an entity's share.
    former: HashMap<String, Arc<str>>,
    /// The prefab of each placement of the scene, by its ID, which says those of its entities.
    placed: HashMap<&'a str, &'a ResolvedScene>,
}

impl Paths<'_> {
    /// The record that `name` names in a reference or a parent, if the scene has it, and its path
    /// now, or the last that the scene's files lead to. A path that the scene's files say is a former
    /// one is the one that their author means, whatever a prefab gives that path since; but where it
    /// leads to nothing, it is the path of the entity that has it.
    fn get(&self, name: &str) -> (Option<u32>, String) {
        let mut path = name.to_owned();
        for _ in 0..MAX_FOLLOWED {
            if let Some(next) = followed(&self.former, &path) {
                path = next;
            } else if let Some(&index) = self.index.get(&path) {
                return (Some(index), path);
            } else if let Some(next) = self.followed_inside(&path) {
                path = next;
            } else {
                break;
            }
        }
        match self.index.get(name) {
            Some(&index) => (Some(index), name.to_owned()),
            None => (None, path),
        }
    }

    /// The path now of `path`, which an override of a placement names: one that the placement's
    /// prefab gives another entity of its own since, or `path` itself.
    fn inside(&self, path: &str) -> String {
        let mut now = path.to_owned();
        for _ in 0..MAX_FOLLOWED {
            if self.index.contains_key(&now) {
                return now;
            }
            match self.followed_inside(&now) {
                Some(next) => now = next,
                None => break,
            }
        }
        path.to_owned()
    }

    /// The path that stands for `path`, into a placement, as its prefab says.
    fn followed_inside(&self, path: &str) -> Option<String> {
        let (id, inner) = path.split_once('/')?;
        Some(under(id, &self.placed.get(id)?.followed(inner)?))
    }

    /// The ID of the placement that `path` leads into, past its root, if it leads into one.
    fn placement<'p>(&self, path: &'p str) -> Option<&'p str> {
        let (id, _) = path.split_once('/')?;
        self.placed.contains_key(id).then_some(id)
    }
}

/// The most steps from an identity that an entity had to the one that it has now: an entity is under
/// at most [`MAX_NESTING`] placements, each of which may lead elsewhere once in its scene's files and
/// once in its prefab's; more would lead in a circle.
const MAX_FOLLOWED: usize = 4 * MAX_NESTING;

/// The path that `former` gives in place of `path`: that of the longest path in it that `path` is
/// or is under, followed by the rest. A former path has at most [`MAX_NESTING`] + 1 parts.
pub(crate) fn followed(former: &HashMap<String, Arc<str>>, path: &str) -> Option<String> {
    if former.is_empty() {
        return None;
    }
    if let Some(now) = former.get(path) {
        return Some(now.to_string());
    }
    let ends: Vec<usize> = path
        .match_indices('/')
        .map(|(at, _)| at)
        .take(MAX_NESTING + 1)
        .collect();
    ends.into_iter().rev().find_map(|at| {
        let now = former.get(&path[..at])?;
        Some(format!("{now}{}", &path[at..]))
    })
}

/// Names entities by their paths from the scene's root, and assets by the short names of the file's
/// table, as a scene file names them; reading only, as nothing writes a scene file through it.
struct SceneNames<'a> {
    paths: &'a Paths<'a>,
    /// Those of the file that is read.
    assets: &'a HashMap<String, AssetId>,
    /// The paths read since they were last taken that lead into a placement whose prefab has no
    /// entity there: references to no entity.
    gone: RefCell<Vec<String>>,
}

impl SceneNames<'_> {
    /// The paths read since this was last called that lead into a placement whose prefab has no
    /// entity there.
    fn take_gone(&self) -> Vec<String> {
        self.gone.take()
    }
}

impl References for SceneNames<'_> {
    fn name(&self, _: u64) -> Option<String> {
        None
    }

    /// `""` is no entity, and so is a path into a placement whose prefab has no entity there, as a
    /// save reads a reference to an entity that a scene no longer holds.
    fn entity(&self, name: &str) -> Option<u64> {
        if name.is_empty() {
            return Some(NO_RECORD);
        }
        let (index, now) = self.paths.get(name);
        if index.is_none() {
            self.paths.placement(&now)?;
            self.gone.borrow_mut().push(now);
            return Some(NO_RECORD);
        }
        index.map(u64::from)
    }

    fn asset(&self, name: &str) -> Option<u128> {
        self.assets.get(name).map(|id| id.as_u128())
    }
}

/// Resolves the scene file `source`, its text or its binary encoding, the scene `id` named `name`,
/// its parts and the prefabs that they place through `library`, within the scenes being resolved,
/// `chain`.
pub(crate) fn resolve(
    library: &mut SceneLibrary,
    registry: &Registry,
    id: AssetId,
    name: &str,
    source: &SceneFile,
    chain: &mut Vec<(AssetId, String)>,
) -> Result<ResolvedScene, SceneError> {
    let (mut document, encoded) = opened(registry, name, source)?;
    let mut hash = fingerprint(FINGERPRINT_START, &encoded);
    let Layout {
        assets,
        table,
        parts: named_parts,
        mut entries,
    } = layout(&mut document, 0).map_err(|error| SceneError::File {
        scene: name.to_owned(),
        error,
    })?;
    let mut files = Files {
        names: vec![name.to_owned()],
        documents: vec![document],
    };
    let mut assets = vec![assets];
    let mut parts = Vec::with_capacity(named_parts.len());
    let mut sources = Vec::with_capacity(named_parts.len());
    for (part, scene) in &named_parts {
        let (part_name, source) = library.file(*scene, name)?.ok_or_else(|| {
            files.invalid(
                0,
                &[PARTS, part, SCENE],
                "a glTF scene, which is a prefab: a part of a level is a scene file".to_owned(),
            )
        })?;
        sources.push((part_name, source));
    }
    for (index, ((part, scene), (part_name, source))) in
        named_parts.into_iter().zip(&sources).enumerate()
    {
        let (mut document, encoded) = opened(registry, part_name, source)?;
        hash = fingerprint(hash, &encoded);
        let read = layout(&mut document, index + 1);
        files.names.push(part_name.clone());
        files.documents.push(document);
        let read = read.map_err(|error| files.error(index + 1, error))?;
        for key in [ROOT, PARTS] {
            if holds(&files.documents[index + 1], &[key]) {
                return Err(files.invalid(
                    index + 1,
                    &[key],
                    format!("`{name}` has this scene for a part, whose entities alone it holds"),
                ));
            }
        }
        entries.extend(read.entries);
        assets.push(read.assets);
        parts.push(PartFile {
            id: part,
            scene,
            name: part_name.clone(),
            assets: read.table,
        });
    }
    let entry_of = entry_indices(&files, &entries)?;
    // Resolved first: the entities of a prefab are the scene's too.
    let mut prefabs = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Some(prefab) = entry.prefab else {
            prefabs.push(None);
            continue;
        };
        if let Some(part) = parts.iter().find(|part| part.scene == prefab) {
            return Err(files.invalid(
                entry.file,
                &[ENTITIES, entry.id.as_str(), PREFAB],
                format!("`{}` is a part of this level, not a prefab", part.name),
            ));
        }
        prefabs.push(Some(library.resolve_within(registry, prefab, chain)?));
    }
    let mut scene = Resolution {
        registry,
        entries: &entries,
        entry_of,
        prefabs: &prefabs,
        records: Vec::new(),
        paths: Paths::default(),
        at: Vec::with_capacity(entries.len()),
        overrides: (0..entries.len()).map(|_| Overrides::default()).collect(),
        set_aside: vec![Vec::new(); entries.len()],
    };
    scene.paths.placed = entries
        .iter()
        .zip(&prefabs)
        .filter_map(|(entry, prefab)| Some((entry.id.as_str(), prefab.as_ref()?)))
        .collect();
    scene.place(name)?;
    scene.former_paths(&files)?;
    scene.parents(&files)?;
    let mut paths = std::mem::take(&mut scene.paths);
    let names: Vec<SceneNames<'_>> = assets
        .iter()
        .map(|assets| SceneNames {
            paths: &paths,
            assets,
            gone: RefCell::new(Vec::new()),
        })
        .collect();
    scene.components(&mut files, &names)?;
    scene.overrides(&mut files, &names)?;
    drop(names);
    scene.no_former_lives(&mut paths);
    for prefab in prefabs.iter().flatten() {
        hash = fingerprint(hash, &prefab.0.fingerprint.to_le_bytes());
    }
    Ok(scene.finish(id, name, hash, table, parts, paths))
}

/// The document of the scene file `source`, the scene named `name`, and its binary encoding, whose
/// fingerprint is the file's, as cooked: its comments and the way its text lays it out do not change
/// it.
fn opened<'s>(
    registry: &'s Registry,
    name: &str,
    source: &'s SceneFile,
) -> Result<(Document<'s>, Cow<'s, [u8]>), SceneError> {
    let file = |error: ReadError| SceneError::File {
        scene: name.to_owned(),
        error,
    };
    Ok(match source {
        SceneFile::Text(text) => (
            Document::parse(registry, text, Mode::Strict).map_err(file)?,
            Cow::Owned(slime_serialize::encode(text).map_err(file)?),
        ),
        SceneFile::Binary(bytes) => (
            Document::parse_binary(registry, bytes, Mode::Strict).map_err(file)?,
            Cow::Borrowed(bytes.as_slice()),
        ),
    })
}

/// What a cooker checks of a scene file before it cooks it, read without the types of its values
/// (`docs/adr/0095-cooked-scene-files.md`): its table of assets and its entities, each with the
/// line of the text where it is: but in a file of layout 1, which is read as the layout now, whose
/// places are not the text's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOutline {
    /// Whether it says something of the scene's root, or names parts: what a part of a level does
    /// not.
    pub whole: bool,
    /// The assets of its table, in their order.
    pub assets: Vec<OutlineAsset>,
    /// The parts that it names, in their order, for a level of several files.
    pub parts: Vec<OutlinePart>,
    /// The entities that it makes and its placements, in their order.
    pub entities: Vec<OutlineEntity>,
}

/// An asset of a scene file's table, as [`outline`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineAsset {
    /// Its short name, which the file's values use.
    pub name: String,
    /// Its ID, which decides.
    pub id: AssetId,
    /// Where its source was, relative to the scene file's directory, if the table says.
    pub path: Option<String>,
    /// The line of its entry, from 1; `None` in a file of layout 1, and past the first thousand
    /// lines looked for in one file.
    pub line: Option<usize>,
}

/// A part of a level, as [`outline`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlinePart {
    /// Its ID in the file.
    pub id: String,
    /// The scene file that it is.
    pub scene: AssetId,
    /// The line of its record, from 1; `None` as for an asset's ([`OutlineAsset::line`]).
    pub line: Option<usize>,
}

/// An entity of a scene file, or a placement, as [`outline`] reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineEntity {
    /// Its ID in the file.
    pub id: String,
    /// What it places, if it is a placement.
    pub prefab: Option<AssetId>,
    /// The identities that the file says it had before, by their paths from the scene's root; for a
    /// placement, those of its own alone.
    pub former: Vec<String>,
    /// The line of its record, from 1; `None` as for an asset's ([`OutlineAsset::line`]).
    pub line: Option<usize>,
}

/// Reads the scene file `text`, the scene named `name`, without the types of its values, as a
/// cooker does before it cooks it: its version, its table of assets, its parts, its entities, and
/// what each places. It refuses what resolving it refuses of those, without the prefabs that it places: a
/// text that is not TOML or not a scene file's, a key that a scene file does not have, an ID that
/// an entity cannot have, an asset of the table without an ID or named twice, a prefab that the
/// table does not name, a placement that holds components, a former identity that another entity of
/// the file has or had, a parent that names no entity of the file, or a path into one that is not a
/// placement, and entities that would be each other's ancestors. The former identities of a
/// placement's entities, a parent inside a placement, and the values of components and overrides, are checked
/// when the scene is resolved, with its prefabs and the game's types ([`SceneLibrary::resolve`]).
/// It costs about the text's length: the line of each entry is found by a search among the line
/// breaks, and each entity's ancestors are walked once.
///
/// # Errors
///
/// [`SceneError::File`], where, by line and column.
pub fn outline(name: &str, text: &str) -> Result<SceneOutline, SceneError> {
    let file = |error: ReadError| SceneError::File {
        scene: name.to_owned(),
        error,
    };
    let mut registry = Registry::new();
    registry.register::<String>();
    registry.register::<u64>();
    registry.register::<Vec<String>>();
    // Lenient, so that the versions of the game's types, which the cooker does not know, are left
    // alone: the layout refuses a key that a scene file does not have whatever the mode.
    let mut document = Document::parse(&registry, text, Mode::Lenient).map_err(file)?;
    let Layout {
        table,
        parts,
        entries,
        ..
    } = layout(&mut document, 0).map_err(file)?;
    let line = |document: &Document<'_>, place: &[&str]| {
        document
            .error_at(place, Problem::Invalid(String::new()))
            .line_and_column()
            .map(|(line, _)| line)
    };
    let ids: HashMap<&str, usize> = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.id.as_str(), index))
        .collect();
    // The identities that they had before, which a parent may still be named by.
    let mut former: HashMap<&str, usize> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        for old in &entry.former {
            let other = former.insert(old, index).map(|other| &entries[other].id);
            former_of_one(old, &entry.id, ids.contains_key(old.as_str()), other).map_err(
                |reason| {
                    let place = [ENTITIES, entry.id.as_str(), FORMER];
                    file(document.error_at(&place, Problem::Invalid(reason)))
                },
            )?;
        }
    }
    for (index, entry) in entries.iter().enumerate() {
        for old in entry.former_inside.iter().flat_map(|(_, olds)| olds) {
            former.entry(old).or_insert(index);
        }
    }
    // Each entity's parent in the file: the root, an entity of the file, or the placement that its
    // parent's path goes into.
    let mut parents = Vec::with_capacity(entries.len());
    for entry in &entries {
        let parent = match entry.parent.as_deref() {
            None | Some(ROOT_NAME) => None,
            Some(parent) => {
                let (first, inside) = parent.split_once('/').unwrap_or((parent, ""));
                let before = || {
                    // The longest first, and before those that live, as the reader follows them.
                    let slashes = parent.match_indices('/').map(|(at, _)| at);
                    let ends: Vec<usize> = slashes.take(MAX_NESTING + 1).collect();
                    let mut ends = std::iter::once(parent.len()).chain(ends.into_iter().rev());
                    ends.find_map(|end| former.get(&parent[..end]).copied())
                };
                match (before(), ids.get(first)) {
                    (Some(index), _) => Some(index),
                    (_, Some(&index)) if inside.is_empty() || entries[index].prefab.is_some() => {
                        Some(index)
                    }
                    _ => {
                        return Err(file(document.error_at(
                            &[ENTITIES, entry.id.as_str(), PARENT],
                            Problem::Invalid(format!("no entity `{parent}` in this file")),
                        )));
                    }
                }
            }
        };
        parents.push(parent);
    }
    // Each entity's ancestors walked once: a walk that comes back to an entity of its own is a
    // cycle, named by its first entity in the file.
    let mut walked = vec![Walked::Not; entries.len()];
    for start in 0..entries.len() {
        let mut next = Some(start);
        while let Some(at) = next {
            match walked[at] {
                Walked::Done => break,
                Walked::Now => {
                    let mut first = at;
                    let mut on = parents[at];
                    while let Some(member) = on.filter(|&member| member != at) {
                        first = first.min(member);
                        on = parents[member];
                    }
                    let id = entries[first].id.as_str();
                    return Err(file(document.error_at(
                        &[ENTITIES, id, PARENT],
                        Problem::Invalid(format!("`{id}` would be its own ancestor")),
                    )));
                }
                Walked::Not => {
                    walked[at] = Walked::Now;
                    next = parents[at];
                }
            }
        }
        let mut done = Some(start);
        while let Some(at) = done.filter(|&at| walked[at] == Walked::Now) {
            walked[at] = Walked::Done;
            done = parents[at];
        }
    }
    Ok(SceneOutline {
        whole: [ROOT, PARTS].iter().any(|key| holds(&document, &[key])),
        assets: table
            .into_iter()
            .map(|asset| OutlineAsset {
                line: line(&document, &[ASSETS, asset.name.as_str()]),
                name: asset.name,
                id: asset.id,
                path: asset.path,
            })
            .collect(),
        parts: parts
            .into_iter()
            .map(|(id, scene)| OutlinePart {
                line: line(&document, &[PARTS, id.as_str()]),
                id,
                scene,
            })
            .collect(),
        entities: entries
            .into_iter()
            .map(|entry| OutlineEntity {
                line: line(&document, &[ENTITIES, entry.id.as_str()]),
                id: entry.id,
                prefab: entry.prefab,
                former: entry.former,
            })
            .collect(),
    })
}

/// How far [`outline`] walked an entity's ancestors.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Walked {
    /// Not yet.
    Not,
    /// On the walk that goes on.
    Now,
    /// To the root: no cycle goes through it.
    Done,
}

/// The index of each of `entries`, by its ID.
///
/// # Errors
///
/// For an ID that two of `files` give: a level's entities have their IDs apart in all its files.
fn entry_indices<'a>(
    files: &Files<'_>,
    entries: &'a [Entry],
) -> Result<HashMap<&'a str, usize>, SceneError> {
    let mut indices: HashMap<&str, usize> = HashMap::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        if let Some(other) = indices.insert(entry.id.as_str(), index) {
            return Err(files.invalid(
                entry.file,
                &[ENTITIES, entry.id.as_str()],
                format!(
                    "`{}` holds an entity `{}` already: an ID names one entity in all the files of a \
                     level",
                    files.names[entries[other].file], entry.id
                ),
            ));
        }
    }
    Ok(indices)
}

/// Reads the layout of a scene file, the one at `file` among those of its scene: its version, its
/// table of assets, its parts, and its entities' records, their components and its overrides left to
/// read once the prefabs are resolved. A document of an earlier layout is brought to this one first.
fn layout(document: &mut Document<'_>, file: usize) -> Result<Layout, ReadError> {
    let said = document.read(&[LAYOUT], "u64", None)?;
    let version = scene_upgrade::version(said.as_ref())
        .map_err(|problem| document.error_at(&[LAYOUT], problem))?;
    if version < LAYOUT_VERSION {
        // Checked before the sections move: what layout 1 did not have is told at its line.
        known(
            document,
            &[],
            &[LAYOUT, ASSETS, ROOT, ENTITIES, CHANGED, ADDED, REMOVED],
        )?;
        document.upgrade(scene_upgrade::upgraded)?;
    } else {
        known(document, &[], &[LAYOUT, ASSETS, PARTS, ROOT, ENTITIES])?;
        if document.has_versions() {
            return Err(document.error_at(
                &[],
                Problem::Invalid(format!(
                    "a scene file says the versions of its types in its entities, under `{VERSIONS}`, \
                     not at its top"
                )),
            ));
        }
    }
    let versions = |document: &mut Document<'_>, holder: &[&str]| {
        if version < LAYOUT_VERSION {
            // Said at the document's top, for all of it.
            return Ok(());
        }
        document.versions_at(holder, VERSIONS)
    };
    let mut assets = HashMap::new();
    let mut written = Vec::new();
    let mut named: HashMap<AssetId, String> = HashMap::new();
    for name in table(document, &[ASSETS])? {
        let place = [ASSETS, name.as_str()];
        known(document, &place, &[ID, PATH])?;
        let id_place = [ASSETS, name.as_str(), ID];
        let id = match document.read(&id_place, "String", None)? {
            Some(Value::Text(text)) => AssetId::from_str(&text).map_err(|_| {
                document.error_at(
                    &id_place,
                    Problem::Invalid(format!("`{text}` is not an asset ID")),
                )
            })?,
            _ => {
                return Err(document.error_at(
                    &place,
                    Problem::Invalid("an asset of the table gives its `id`".to_owned()),
                ));
            }
        };
        let path = text(document, &[ASSETS, name.as_str(), PATH])?;
        if let Some(other) = named.insert(id, name.clone()) {
            return Err(document.error_at(
                &id_place,
                Problem::Invalid(format!("the asset {id} is named `{other}` already")),
            ));
        }
        written.push(AssetName {
            name: name.clone(),
            id,
            path,
        });
        assets.insert(name, id);
    }
    // The asset that the text at `place` names, if the document holds one.
    let asset = |document: &mut Document<'_>, place: &[&str]| match text(document, place)? {
        Some(name) => match assets.get(&name) {
            Some(&id) => Ok(Some(id)),
            None => Err(document.error_at(
                place,
                Problem::Invalid(format!("no asset `{name}` in the table of assets")),
            )),
        },
        None => Ok(None),
    };
    let mut parts: Vec<(String, AssetId)> = Vec::new();
    for id in table(document, &[PARTS])? {
        let place = [PARTS, id.as_str()];
        if let Err(reason) = valid_id(&id) {
            return Err(document.error_at(&place, Problem::Invalid(reason)));
        }
        known(document, &place, &[SCENE])?;
        let scene = asset(document, &[PARTS, id.as_str(), SCENE])?.ok_or_else(|| {
            document.error_at(
                &place,
                Problem::Invalid("a part names its `scene`, an asset of the table".to_owned()),
            )
        })?;
        if let Some((other, _)) = parts.iter().find(|(_, other)| *other == scene) {
            return Err(document.error_at(
                &place,
                Problem::Invalid(format!("the part `{other}` is the same scene file")),
            ));
        }
        parts.push((id, scene));
    }
    if holds(document, &[ROOT]) {
        known(document, &[ROOT], &[VERSIONS, COMPONENTS])?;
        table(document, &[ROOT, COMPONENTS])?;
        versions(document, &[ROOT])?;
    }
    let mut entries = Vec::new();
    for id in table(document, &[ENTITIES])? {
        let place = [ENTITIES, id.as_str()];
        if let Err(reason) = valid_id(&id) {
            return Err(document.error_at(&place, Problem::Invalid(reason)));
        }
        let keys = known(
            document,
            &place,
            &[
                PARENT, PREFAB, FORMER, VERSIONS, COMPONENTS, CHANGED, ADDED, REMOVED,
            ],
        )?;
        versions(document, &place)?;
        let parent = text(document, &[ENTITIES, id.as_str(), PARENT])?;
        let prefab = asset(document, &[ENTITIES, id.as_str(), PREFAB])?;
        for key in &keys {
            let place = [ENTITIES, id.as_str(), key.as_str()];
            let reason = match (key.as_str(), prefab) {
                (COMPONENTS, Some(_)) => {
                    "a placement's components are its prefab's: what it changes of them goes in \
                     `changed`, `added` and `removed`"
                        .to_owned()
                }
                (CHANGED | ADDED | REMOVED, None) => format!(
                    "`{id}` is an entity that this scene makes, not a placement: its record holds \
                     its components"
                ),
                (COMPONENTS | CHANGED | ADDED | REMOVED, _) => {
                    table(document, &place)?;
                    continue;
                }
                _ => continue,
            };
            return Err(document.error_at(&place, Problem::Invalid(reason)));
        }
        let (former, former_inside) = former(document, &id, prefab.is_some())?;
        entries.push(Entry {
            file,
            id,
            parent,
            prefab,
            former,
            former_inside,
        });
    }
    Ok(Layout {
        assets,
        table: written,
        parts,
        entries,
    })
}

/// The former identities that the record of the entity `id` says, of a placement if `placement`:
/// its own, and those of its prefab's entities, by their paths from it. An entity's are a list; a
/// placement's a table of lists, its own under `.`, or a list if it has no other.
#[expect(clippy::type_complexity, reason = "the two halves of one key")]
fn former(
    document: &mut Document<'_>,
    id: &str,
    placement: bool,
) -> Result<(Vec<String>, Vec<(String, Vec<String>)>), ReadError> {
    let place = [ENTITIES, id, FORMER];
    if !document.is_table(&place) || !placement {
        return Ok((
            texts(document.read(&place, "Vec<String>", None)?),
            Vec::new(),
        ));
    }
    let mut own = Vec::new();
    let mut inside = Vec::new();
    for path in document.keys(&place) {
        let olds = texts(document.read(&[ENTITIES, id, FORMER, &path], "Vec<String>", None)?);
        if path == ROOT_NAME {
            own = olds;
        } else {
            inside.push((path, olds));
        }
    }
    Ok((own, inside))
}

/// The text at `place`, if the document holds something there.
fn text(document: &mut Document<'_>, place: &[&str]) -> Result<Option<String>, ReadError> {
    Ok(match document.read(place, "String", None)? {
        Some(Value::Text(text)) => Some(text),
        _ => None,
    })
}

/// Accepts `former` as an identity that the entity `now` had, refuses it with the reason otherwise:
/// it is no path, an entity of the scene's files has it, if `lives`, or `other` had it too.
fn former_of_one(
    former: &str,
    now: &str,
    lives: bool,
    other: Option<impl std::fmt::Display>,
) -> Result<(), String> {
    if !valid_former(former) {
        Err(format!("`{former}` is not a path of IDs"))
    } else if lives {
        Err(format!(
            "`{former}` is the former identity of `{now}`, and an entity of the scene has it: what \
             named the one would name the other"
        ))
    } else if let Some(other) = other {
        Err(format!(
            "`{former}` is the former identity of `{other}` already"
        ))
    } else {
        Ok(())
    }
}

/// Whether an entity can have had the path `former`: IDs of the entities of scene files, or of glTF
/// nodes within a placement, whose nesting bounds how many.
fn valid_former(former: &str) -> bool {
    let mut parts = former.split('/').take(MAX_NESTING + 2);
    parts.next().is_some_and(|first| valid_id(first).is_ok())
        && parts.all(|part| !matches!(part, "" | "." | ".."))
        && former.split('/').nth(MAX_NESTING + 1).is_none()
}

/// The most bytes that an entity's ID takes, as many as a file's name on most systems: identities
/// repeat it, for each entity of a placement and in each link and report, so that a small file with
/// an ID without a bound would fill the memory.
pub(crate) const MAX_ID: usize = 255;

/// Accepts an ID that an entity of a scene file may have, refuses it with the reason otherwise.
pub(crate) fn valid_id(id: &str) -> Result<(), String> {
    if id.is_empty() {
        Err("an entity's ID is not empty".to_owned())
    } else if id.len() > MAX_ID {
        Err(format!(
            "an entity's ID takes at most {MAX_ID} bytes, and `{}…` takes {}",
            &id[..id.floor_char_boundary(20)],
            id.len()
        ))
    } else if id.contains('/') {
        Err(format!(
            "`{id}` holds `/`, which joins the IDs of an identity's parts"
        ))
    } else if id.starts_with('#') {
        Err(format!(
            "`{id}` starts with `#`, as the IDs that glTF nodes without names take"
        ))
    } else if id == ROOT_NAME {
        Err(format!("`{ROOT_NAME}` names the scene's root"))
    } else if id == ".." {
        Err("`..` names no entity".to_owned())
    } else {
        Ok(())
    }
}

/// Whether the document holds something at `place`, which is not empty.
fn holds(document: &Document<'_>, place: &[&str]) -> bool {
    let (last, parent) = place.split_last().expect("a place within the document");
    document.keys(parent).iter().any(|key| key == last)
}

/// The keys of the table at `place`; none if the document holds nothing there.
///
/// # Errors
///
/// When it holds something other than a table there.
pub(crate) fn table(document: &Document<'_>, place: &[&str]) -> Result<Vec<String>, ReadError> {
    if document.is_table(place) {
        Ok(document.keys(place))
    } else if holds(document, place) {
        Err(document.error_at(place, Problem::Invalid("a table".to_owned())))
    } else {
        Ok(Vec::new())
    }
}

/// The keys of the table at `place`, each one of `known`.
///
/// # Errors
///
/// When it holds something other than a table, or a key that is not one of `known`.
fn known(
    document: &Document<'_>,
    place: &[&str],
    known: &[&str],
) -> Result<Vec<String>, ReadError> {
    let keys = table(document, place)?;
    if let Some(key) = keys.iter().find(|key| !known.contains(&key.as_str())) {
        let mut at = place.to_vec();
        at.push(key);
        return Err(document.error_at(
            &at,
            Problem::UnknownField {
                field: key.clone(),
                known: known.iter().map(|&key| key.to_owned()).collect(),
            },
        ));
    }
    Ok(keys)
}

/// A scene file being resolved: its records, as its entries and its prefabs give them, then its
/// values and its overrides.
struct Resolution<'a> {
    registry: &'a Registry,
    entries: &'a [Entry],
    /// The index of each entry, by its ID: an override finds its placement in it, rather than
    /// among all the entries.
    entry_of: HashMap<&'a str, usize>,
    /// Each entry's prefab, resolved, if it is a placement.
    prefabs: &'a [Option<ResolvedScene>],
    records: Vec<Record>,
    /// The records' paths, until their values are read.
    paths: Paths<'a>,
    /// The index of each entry's record, the root's of its placement for a placement.
    at: Vec<u32>,
    /// Each entry's overrides, as the file writes them, for a placement.
    overrides: Vec<Overrides>,
    /// Each entry's overrides set aside, for a placement.
    set_aside: Vec<Vec<SetAside>>,
}

impl Resolution<'_> {
    /// Makes the root's record, and those of the entries, each placement's its prefab's, under its
    /// ID.
    ///
    /// # Errors
    ///
    /// [`SceneError::TooLarge`] for a scene of more than [`MAX_ENTITIES`](crate::MAX_ENTITIES) entities, or whose
    /// placements' copies of their prefabs take more than [`MAX_SCENE_SIZE`](crate::MAX_SCENE_SIZE) bytes: the scene
    /// `name`.
    fn place(&mut self, name: &str) -> Result<(), SceneError> {
        let too_large = || SceneError::TooLarge {
            scene: name.to_owned(),
        };
        // Counted before anything is made, so that a scene too large costs nothing.
        let placed = self.entries.iter().zip(self.prefabs);
        let entities =
            entity_count(placed.map(|(entry, prefab)| (entry.id.as_str(), prefab.as_ref())))
                .ok_or_else(too_large)?;
        self.records.reserve(entities);
        self.records.push(Record {
            path: Vec::new(),
            parent: None,
            components: Vec::new(),
            placement: None,
        });
        self.paths.index.insert(ROOT_NAME.to_owned(), 0);
        for (entry, prefab) in self.entries.iter().zip(self.prefabs) {
            let base = u32::try_from(self.records.len()).map_err(|_| too_large())?;
            self.at.push(base);
            let Some(prefab) = prefab else {
                self.paths.index.insert(entry.id.clone(), base);
                self.records.push(Record {
                    path: vec![entry.id.clone()],
                    parent: None,
                    components: Vec::new(),
                    placement: None,
                });
                continue;
            };
            for record in &prefab.0.records {
                let mut path = Vec::with_capacity(record.path.len() + 1);
                path.push(entry.id.clone());
                path.extend(record.path.iter().cloned());
                let index = u32::try_from(self.records.len()).map_err(|_| too_large())?;
                self.paths.index.insert(path.join("/"), index);
                self.records.push(Record {
                    path,
                    parent: record.parent.map(|parent| parent + base),
                    components: record
                        .components
                        .iter()
                        .map(|(name, value)| (name.clone(), shifted(value.clone(), base)))
                        .collect(),
                    placement: record.placement.clone(),
                });
            }
            let root = &mut self.records[base as usize];
            if !root.components.iter().any(|(name, _)| name == "Name") {
                root.components
                    .push(("Name".to_owned(), Name(entry.id.clone()).to_value()));
            }
        }
        Ok(())
    }

    /// Reads the former identities that the scene's files say.
    ///
    /// # Errors
    ///
    /// A former identity that no entity can have had, that two entities had, or that an entity of the
    /// files has. One of an entity that its prefab does not have is set aside.
    fn former_paths(&mut self, files: &Files<'_>) -> Result<(), SceneError> {
        let entries = self.entries;
        for (index, entry) in entries.iter().enumerate() {
            let own = (ROOT_NAME, &entry.former);
            let inside = entry
                .former_inside
                .iter()
                .map(|(path, olds)| (path.as_str(), olds));
            for (inner, olds) in std::iter::once(own).chain(inside) {
                let now = self.paths.inside(&under(&entry.id, inner));
                if !self.paths.index.contains_key(&now) {
                    let reason = "the prefab has no entity of this ID: its former identity names \
                                  nothing";
                    self.aside(index, &now, None, reason.to_owned());
                    continue;
                }
                let now: Arc<str> = now.into();
                for old in olds {
                    let refused = |reason: String| {
                        files.invalid(entry.file, &[ENTITIES, entry.id.as_str(), FORMER], reason)
                    };
                    let lives = self.entry_of.contains_key(old.as_str());
                    let other = self.paths.former.insert(old.clone(), Arc::clone(&now));
                    former_of_one(old, &now, lives, other).map_err(refused)?;
                }
            }
        }
        Ok(())
    }

    /// Leaves out of `paths` each former identity that an entity of a placement has, set aside: its
    /// prefab gave it since, and what a save says of it is of that entity.
    fn no_former_lives(&mut self, paths: &mut Paths<'_>) {
        if paths.former.is_empty() {
            return;
        }
        let living: Vec<String> = self
            .records
            .iter()
            .map(|record| record.path.join("/"))
            .filter(|path| paths.former.contains_key(path))
            .collect();
        for path in living {
            let now = paths.former.remove(&path);
            if let (Some(now), Some(placement)) = (now, paths.placement(&path)) {
                let reason = format!(
                    "`{now}` had this identity, which the prefab gives an entity of its own since: \
                     a save that names it names that one"
                );
                self.aside(self.entry_of[placement], &path, None, reason);
            }
        }
    }

    /// Gives each entry's record its parent, the root's if it names none. One whose parent is in a
    /// placement whose prefab no longer has it is the root's child, and set aside, as an entity of a
    /// save whose parent the world does not have is left out of its own.
    ///
    /// # Errors
    ///
    /// A parent that the scene does not have, or that another file holds, or an entity that would be
    /// its own ancestor.
    fn parents(&mut self, files: &Files<'_>) -> Result<(), SceneError> {
        let entries = self.entries;
        let refused = |entry: &Entry, reason: String| {
            files.invalid(entry.file, &[ENTITIES, entry.id.as_str(), PARENT], reason)
        };
        for (index, entry) in entries.iter().enumerate() {
            let parent = match &entry.parent {
                None => 0,
                Some(parent) => match self.paths.get(parent) {
                    (Some(found), now) => {
                        let (first, _) = now.split_once('/').unwrap_or((&now, ""));
                        if let Some(&holder) = self.entry_of.get(first)
                            && entries[holder].file != entry.file
                        {
                            return Err(refused(
                                entry,
                                format!(
                                    "`{parent}` is in `{}`: an entity is in the file of its parent",
                                    files.names[entries[holder].file]
                                ),
                            ));
                        }
                        found
                    }
                    (None, now) => {
                        let Some(placement) = self.placement_of(&now) else {
                            return Err(refused(
                                entry,
                                format!("no entity `{parent}` in this scene"),
                            ));
                        };
                        let reason = format!(
                            "its parent `{parent}` is not in the prefab: the scene's root is its \
                             parent"
                        );
                        self.aside(placement, &entry.id, None, reason);
                        0
                    }
                },
            };
            self.records[self.at[index] as usize].parent = Some(parent);
        }
        for (entry, &at) in self.entries.iter().zip(&self.at) {
            let mut next = self.records[at as usize].parent;
            let mut steps = 0;
            while let Some(parent) = next {
                steps += 1;
                if parent == at || steps > self.records.len() {
                    return Err(refused(
                        entry,
                        format!("`{}` would be its own ancestor", entry.id),
                    ));
                }
                next = self.records[parent as usize].parent;
            }
        }
        Ok(())
    }

    /// Reads the components of the root and of the entities that the file makes; the root holds
    /// [`Transform::IDENTITY`] unless the file gives it another.
    fn components(
        &mut self,
        files: &mut Files<'_>,
        names: &[SceneNames<'_>],
    ) -> Result<(), SceneError> {
        let registry = self.registry;
        let mut read = |file: usize, place: &[&str]| {
            read_components(registry, &mut files.documents[file], place, &names[file])
                .map_err(|error| files.error(file, error))
        };
        let (components, gone) = read(0, &[ROOT, COMPONENTS])?;
        self.records[0].components = components;
        self.report_gone(ROOT_NAME, gone);
        if !self.records[0]
            .components
            .iter()
            .any(|(name, _)| name == "Transform")
        {
            self.records[0]
                .components
                .push(("Transform".to_owned(), Transform::IDENTITY.to_value()));
        }
        let entries = self.entries;
        for (index, entry) in entries.iter().enumerate() {
            if self.prefabs[index].is_none() {
                let place = [ENTITIES, entry.id.as_str(), COMPONENTS];
                let (components, gone) = read(entry.file, &place)?;
                self.records[self.at[index] as usize].components = components;
                self.report_gone(&entry.id, gone);
            }
        }
        Ok(())
    }

    /// Reports the references of the components of the file's entity `id`, each with its component,
    /// to entities that the prefab of the placement they lead into no longer has.
    fn report_gone(&mut self, id: &str, gone: Vec<(String, String)>) {
        for (component, path) in gone {
            if let Some(placement) = self.placement_of(&path) {
                self.aside(placement, id, Some(&component), gone_reason(&path));
            }
        }
    }

    /// The entry of the placement that `path` leads into, past its root, if it leads into one.
    fn placement_of(&self, path: &str) -> Option<usize> {
        let (first, _) = path.split_once('/')?;
        self.entry_of
            .get(first)
            .copied()
            .filter(|&entry| self.prefabs[entry].is_some())
    }

    /// Reads the placements' overrides and applies them, in the order that saves apply theirs: the
    /// entities removed, the components removed, added, then changed. One whose entity or component
    /// the prefab no longer has, or that no longer fits it, is set aside; so is a reference to an
    /// entity that a prefab no longer has, which refers to no entity. The entities removed are all
    /// found before any is removed; an entity of the file under one removed, or a placement, is the
    /// root's child then, and set aside, as a save keeps an entity that it does not remove.
    ///
    /// # Errors
    ///
    /// An override of something other than a placement's entity, a component given twice for one
    /// entity, a change that changes nothing, or a value that its type refuses.
    fn overrides(
        &mut self,
        files: &mut Files<'_>,
        names: &[SceneNames<'_>],
    ) -> Result<(), SceneError> {
        let mut removed = vec![false; self.records.len()];
        let steps: [Step<'_>; 4] = [
            Self::entities_removed,
            Self::components_removed,
            Self::components_added,
            Self::components_changed,
        ];
        let entries = self.entries;
        for (step, read) in steps.into_iter().enumerate() {
            let mut found = Vec::new();
            for (index, entry) in entries.iter().enumerate() {
                if self.prefabs[index].is_none() {
                    continue;
                }
                let mut at = Overridden {
                    index,
                    id: &entry.id,
                    document: &mut files.documents[entry.file],
                    names: &names[entry.file],
                    removed: &removed,
                    found: &mut found,
                };
                read(self, &mut at).map_err(|error| files.error(entry.file, error))?;
            }
            if step == 0 {
                self.remove(&found, &mut removed);
            }
        }
        self.compact(&removed);
        Ok(())
    }

    /// Reads the entities that the placement `at` removes of its prefab.
    fn entities_removed(&mut self, at: &mut Overridden<'_, '_>) -> Result<(), ReadError> {
        let record = [ENTITIES, at.id, REMOVED];
        known(
            at.document,
            &record,
            &[ENTITIES_REMOVED, COMPONENTS_REMOVED],
        )?;
        let place = [ENTITIES, at.id, REMOVED, ENTITIES_REMOVED];
        for inner in texts(at.document.read(&place, "Vec<String>", None)?) {
            let (path, inner) = at.target(&place, &inner)?;
            if inner.is_empty() {
                return Err(at.document.error_at(
                    &place,
                    Problem::Invalid(format!(
                        "`{path}` is a placement: remove its record to remove it"
                    )),
                ));
            }
            match at.find(&path) {
                Ok(index) => at.found.push(index),
                Err(reason) => self.aside(at.index, &path, None, reason),
            }
            self.overrides[at.index].removed.push(inner);
        }
        Ok(())
    }

    /// Reads and applies the components that the placement `at` removes.
    fn components_removed(&mut self, at: &mut Overridden<'_, '_>) -> Result<(), ReadError> {
        let mut given = HashSet::new();
        for key in table(at.document, &[ENTITIES, at.id, REMOVED, COMPONENTS_REMOVED])? {
            let place = [ENTITIES, at.id, REMOVED, COMPONENTS_REMOVED, key.as_str()];
            let (path, inner) = at.target(&place, &key)?;
            let mut components: Vec<String> = Vec::new();
            for component in texts(at.document.read(&place, "Vec<String>", None)?) {
                let name = self.component_name(at.document, &place, &component)?;
                if !given.insert((path.clone(), name.clone())) {
                    return Err(twice(at.document, &place, &name));
                }
                let gone = at.find(&path).and_then(|index| {
                    let held = &mut self.records[index as usize].components;
                    let place = held
                        .iter()
                        .position(|(held, _)| *held == name)
                        .ok_or_else(|| "the entity holds no such component".to_owned())?;
                    held.remove(place);
                    Ok(())
                });
                if let Err(reason) = gone {
                    self.aside(at.index, &path, Some(&name), reason);
                }
                components.push(name);
            }
            self.overrides[at.index]
                .removed_components
                .push((inner, components));
        }
        Ok(())
    }

    /// Reads and applies the components that the placement `at` adds.
    fn components_added(&mut self, at: &mut Overridden<'_, '_>) -> Result<(), ReadError> {
        self.each_component(at, ADDED, |scene, at, place, path, component, name| {
            let value = at
                .document
                .read(place, component, Some(at.names))?
                .expect("a key of the table");
            let applied = at.find(path).map(|index| {
                let held = &mut scene.records[index as usize].components;
                match held.iter_mut().find(|(held, _)| held == name) {
                    Some((_, old)) => *old = value.clone(),
                    None => held.push((name.to_owned(), value.clone())),
                }
            });
            Ok((value, applied))
        })
    }

    /// Reads and applies the parts of components that the placement `at` changes.
    fn components_changed(&mut self, at: &mut Overridden<'_, '_>) -> Result<(), ReadError> {
        self.each_component(at, CHANGED, |scene, at, place, path, component, name| {
            let part = at
                .document
                .read_part(place, component, Some(at.names))?
                .expect("a key of the table");
            if matches!(&part, Value::Struct(fields) if fields.is_empty()) {
                return Err(at.document.error_at(
                    place,
                    Problem::Invalid("a change that changes nothing".to_owned()),
                ));
            }
            let registry = scene.registry;
            let applied = at.find(path).and_then(|index| {
                let held = &mut scene.records[index as usize].components;
                let (_, value) = held
                    .iter_mut()
                    .find(|(held, _)| held == name)
                    .ok_or_else(|| "the entity holds no such component".to_owned())?;
                let mut overlaid = value.clone();
                registry
                    .overlay(name, &mut overlaid, &part)
                    .map_err(|error| error.to_string())?;
                *value = overlaid;
                Ok(())
            });
            Ok((part, applied))
        })
    }

    /// Reads each component of the section `section`, [`ADDED`] or [`CHANGED`], of the placement
    /// `at`, by `apply`, which gives its value and why it could not be applied, if it could not: at
    /// its place in the document, for the entity of a path, under a name that the document gives a
    /// type, and the type's own.
    fn each_component(
        &mut self,
        at: &mut Overridden<'_, '_>,
        section: &str,
        mut apply: impl FnMut(
            &mut Self,
            &mut Overridden<'_, '_>,
            &[&str],
            &str,
            &str,
            &str,
        ) -> Result<(Value, Result<(), String>), ReadError>,
    ) -> Result<(), ReadError> {
        let mut given = HashSet::new();
        for key in table(at.document, &[ENTITIES, at.id, section])? {
            let place = [ENTITIES, at.id, section, key.as_str()];
            let (path, inner) = at.target(&place, &key)?;
            for component in table(at.document, &place)? {
                let place = [ENTITIES, at.id, section, key.as_str(), component.as_str()];
                let name = self.component_name(at.document, &place, &component)?;
                if !given.insert((path.clone(), name.clone())) {
                    return Err(twice(at.document, &place, &name));
                }
                let (value, applied) = apply(self, at, &place, &path, &component, &name)?;
                for gone in at.names.take_gone() {
                    self.aside(at.index, &path, Some(&name), gone_reason(&gone));
                }
                if let Err(reason) = applied {
                    self.aside(at.index, &path, Some(&name), reason);
                }
                let overrides = &mut self.overrides[at.index];
                let held = if section == ADDED {
                    &mut overrides.added
                } else {
                    &mut overrides.changed
                };
                held.push((inner.clone(), name, value));
            }
        }
        Ok(())
    }

    /// The name of the component type `component`, which an override names at `place`: its name, if
    /// `component` is one of its aliases.
    ///
    /// # Errors
    ///
    /// When the registry holds no type of that name.
    fn component_name(
        &self,
        document: &Document<'_>,
        place: &[&str],
        component: &str,
    ) -> Result<String, ReadError> {
        match self.registry.get(component) {
            Some(registration) => Ok(registration.info().name.clone()),
            None => Err(document.error_at(place, Problem::NotRegistered(component.to_owned()))),
        }
    }

    /// Marks the records `found` removed, with their descendants but the file's entries, its
    /// entities and its placements, which become the root's children, set aside.
    fn remove(&mut self, found: &[u32], removed: &mut [bool]) {
        let children = self.children();
        let mut entry_at = vec![None; self.records.len()];
        for (entry, &at) in self.at.iter().enumerate() {
            entry_at[at as usize] = Some(entry);
        }
        let mut kept = Vec::new();
        let mut next = found.to_vec();
        while let Some(index) = next.pop() {
            if removed[index as usize] {
                continue;
            }
            removed[index as usize] = true;
            for &child in &children[index as usize] {
                match entry_at[child as usize] {
                    Some(entry) => kept.push((entry, child, index)),
                    None => next.push(child),
                }
            }
        }
        for (entry, child, parent) in kept {
            self.records[child as usize].parent = Some(0);
            let parent = self.records[parent as usize].path.join("/");
            if let Some(placement) = self.placement_of(&parent) {
                let reason = format!(
                    "its parent `{parent}` is removed by this scene: the scene's root is its parent"
                );
                let id = self.entries[entry].id.clone();
                self.aside(placement, &id, None, reason);
            }
        }
    }

    /// The indices of each record's children.
    fn children(&self) -> Vec<Vec<u32>> {
        let mut children = vec![Vec::new(); self.records.len()];
        for (index, record) in self.records.iter().enumerate() {
            if let Some(parent) = record.parent {
                children[parent as usize]
                    .push(u32::try_from(index).expect("fewer records than u32::MAX"));
            }
        }
        children
    }

    /// Sets aside an override of the placement `entry`, at `path`.
    fn aside(&mut self, entry: usize, path: &str, component: Option<&str>, reason: String) {
        self.set_aside[entry].push(SetAside {
            entity: path.to_owned(),
            component: component.map(str::to_owned),
            reason,
        });
    }

    /// Leaves out the records removed, and makes the references to them references to no entity.
    fn compact(&mut self, removed: &[bool]) {
        let mut index = vec![NO_RECORD; removed.len()];
        let mut kept = 0;
        for (at, &gone) in removed.iter().enumerate() {
            if !gone {
                index[at] = kept;
                kept += 1;
            }
        }
        let records = std::mem::take(&mut self.records);
        self.records = records
            .into_iter()
            .zip(removed)
            .filter(|(_, gone)| !**gone)
            .map(|(mut record, _)| {
                record.parent = record.parent.map(|parent| {
                    u32::try_from(index[parent as usize]).expect("a parent is kept with its child")
                });
                for (_, value) in &mut record.components {
                    renumbered(value, &index);
                }
                record
            })
            .collect();
        for overrides in &mut self.overrides {
            for (_, _, value) in overrides.added.iter_mut().chain(&mut overrides.changed) {
                renumbered(value, &index);
            }
        }
        for at in &mut self.at {
            *at = u32::try_from(index[*at as usize]).unwrap_or(u32::MAX);
        }
    }

    /// The scene resolved, its placements remembered.
    fn finish(
        mut self,
        id: AssetId,
        name: &str,
        fingerprint: u64,
        assets: Vec<AssetName>,
        parts: Vec<PartFile>,
        paths: Paths<'_>,
    ) -> ResolvedScene {
        let mut set_aside = Vec::new();
        let depth = 1 + self
            .prefabs
            .iter()
            .flatten()
            .map(|prefab| prefab.0.depth)
            .max()
            .unwrap_or(0);
        for (index, entry) in self.entries.iter().enumerate() {
            let Some(prefab) = &self.prefabs[index] else {
                continue;
            };
            set_aside.extend(prefab.0.set_aside.iter().map(|aside| SetAside {
                entity: format!("{}/{}", entry.id, aside.entity),
                ..aside.clone()
            }));
            set_aside.extend(self.set_aside[index].iter().cloned());
            // A placement removed with the entity it was a child of is remembered no more.
            let Some(record) = self.records.get_mut(self.at[index] as usize) else {
                continue;
            };
            let former = &mut self.overrides[index].former;
            // Where each entity's are: a file may name one by its path now, and by one that it had.
            let mut held_at: HashMap<Vec<String>, usize> = HashMap::new();
            for (inner, olds) in &entry.former_inside {
                let now = paths.inside(&under(&entry.id, inner));
                let inner: Vec<String> = now.split('/').skip(1).map(str::to_owned).collect();
                match held_at.get(&inner) {
                    Some(&at) => former[at].1.extend(olds.iter().cloned()),
                    None => {
                        held_at.insert(inner.clone(), former.len());
                        former.push((inner, olds.clone()));
                    }
                }
            }
            record.placement = Some(Arc::new(Placement {
                prefab: prefab.clone(),
                overrides: std::mem::take(&mut self.overrides[index]),
                set_aside: std::mem::take(&mut self.set_aside[index]),
            }));
        }
        let following = self
            .entries
            .iter()
            .zip(self.prefabs)
            .filter_map(|(entry, prefab)| Some((entry, prefab.as_ref()?)))
            .filter(|(_, prefab)| !prefab.0.former.is_empty() || !prefab.0.following.is_empty())
            .map(|(entry, prefab)| (entry.id.clone(), prefab.clone()))
            .collect();
        let entries = self
            .entries
            .iter()
            .filter(|entry| entry.file > 0 || !entry.former.is_empty())
            .map(|entry| {
                let facts = EntryFacts {
                    part: entry.file.checked_sub(1),
                    former: entry.former.clone(),
                };
                (entry.id.clone(), facts)
            })
            .collect();
        ResolvedScene(Arc::new(Resolved {
            id,
            name: name.to_owned(),
            fingerprint,
            depth,
            size: size(&self.records, &set_aside),
            records: self.records,
            set_aside,
            assets,
            parts,
            entries,
            former: paths.former,
            following,
        }))
    }
}

/// A step of reading the overrides of a placement.
type Step<'s> = fn(&mut Resolution<'s>, &mut Overridden<'_, '_>) -> Result<(), ReadError>;

/// A placement whose overrides are read.
struct Overridden<'a, 'd> {
    /// The index of its entry.
    index: usize,
    id: &'a str,
    /// The document of its file.
    document: &'a mut Document<'d>,
    names: &'a SceneNames<'a>,
    /// Whether each record is removed by the scene.
    removed: &'a [bool],
    /// The records that the scene removes, as they are found.
    found: &'a mut Vec<u32>,
}

impl Overridden<'_, '_> {
    /// The entity that the override of `inner`, a path from the placement, `.` for itself, at
    /// `place`, is for: its path from the scene's root, and its IDs from the placement's, those that
    /// its prefab gives it now.
    ///
    /// # Errors
    ///
    /// When `inner` is not a path of IDs.
    fn target(&self, place: &[&str], inner: &str) -> Result<(String, Vec<String>), ReadError> {
        if inner.split('/').any(str::is_empty) {
            return Err(self.document.error_at(
                place,
                Problem::Invalid(format!("`{inner}` is not a path of IDs")),
            ));
        }
        let path = self.names.paths.inside(&under(self.id, inner));
        let inner = path.split('/').skip(1).map(str::to_owned).collect();
        Ok((path, inner))
    }

    /// The index of the record of `path`, unless the scene no longer has it, or removed it.
    fn find(&self, path: &str) -> Result<u32, String> {
        match self.names.paths.index.get(path) {
            Some(&index) if !self.removed[index as usize] => Ok(index),
            Some(_) => Err("the scene removes this entity".to_owned()),
            None => Err("the prefab has no entity of this ID".to_owned()),
        }
    }
}

/// The path from a scene's root of what `inner` names from its entity `id`: `id` itself for `.`.
pub(crate) fn under(id: &str, inner: &str) -> String {
    if inner == ROOT_NAME {
        id.to_owned()
    } else {
        format!("{id}/{inner}")
    }
}

/// Reads the components of the table at `place`, by their types' names, aliases given their names,
/// and the references that they hold, each with its component, to entities that the prefab of the
/// placement they lead into no longer has.
///
/// # Errors
///
/// A type that the registry does not hold, a value that its type refuses, or a type given twice,
/// by its name and an alias.
fn read_components(
    registry: &Registry,
    document: &mut Document<'_>,
    place: &[&str],
    names: &SceneNames<'_>,
) -> Result<(Components, Vec<(String, String)>), ReadError> {
    let mut components: Vec<(String, Value)> = Vec::new();
    let mut gone = Vec::new();
    for component in document.keys(place) {
        let mut at = place.to_vec();
        at.push(&component);
        let value = document
            .read(&at, &component, Some(names))?
            .expect("a key of the table");
        let name = registry.get(&component).map_or_else(
            || component.clone(),
            |registration| registration.info().name.clone(),
        );
        if components.iter().any(|(held, _)| *held == name) {
            return Err(document.error_at(
                &at,
                Problem::Invalid(format!("the entity holds `{name}` already")),
            ));
        }
        gone.extend(
            names
                .take_gone()
                .into_iter()
                .map(|path| (name.clone(), path)),
        );
        components.push((name, value));
    }
    Ok((components, gone))
}

/// The error of a component that an override gives twice for one entity, at `place`, by its name and
/// an alias.
fn twice(document: &Document<'_>, place: &[&str], name: &str) -> ReadError {
    document.error_at(
        place,
        Problem::Invalid(format!("the entity's `{name}` is given twice")),
    )
}

/// Why a reference to `path`, which leads into a placement whose prefab has no entity there, refers
/// to no entity.
fn gone_reason(path: &str) -> String {
    format!("it refers to `{path}`, which the prefab does not have: to no entity")
}

/// Components, by their types' names.
type Components = Vec<(String, Value)>;

/// The texts of a list of text, as `Vec<String>` reads it.
fn texts(value: Option<Value>) -> Vec<String> {
    match value {
        Some(Value::List(values)) => values
            .into_iter()
            .filter_map(|value| match value {
                Value::Text(text) => Some(text),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `value`, a prefab's, its references to the prefab's records moved by `base`, where the prefab's
/// records are among a scene's.
fn shifted(mut value: Value, base: u32) -> Value {
    for_each_entity(&mut value, &mut |bits| {
        if *bits != NO_RECORD {
            *bits += u64::from(base);
        }
    });
    value
}

/// Renumbers the references of `value` to records as `index` does, which holds each record's new
/// index, or [`NO_RECORD`] for one left out.
fn renumbered(value: &mut Value, index: &[u64]) {
    for_each_entity(value, &mut |bits| {
        if *bits != NO_RECORD {
            *bits = index[*bits as usize];
        }
    });
}

/// Calls `visit` on the bits of every reference to an entity that `value` holds.
pub(crate) fn for_each_entity(value: &mut Value, visit: &mut impl FnMut(&mut u64)) {
    match value {
        Value::Entity(bits) => visit(bits),
        Value::Struct(fields) | Value::Enum(_, fields) => {
            for (_, field) in fields {
                for_each_entity(field, visit);
            }
        }
        Value::Option(Some(held)) => for_each_entity(held, visit),
        Value::List(elements) => {
            for element in elements {
                for_each_entity(element, visit);
            }
        }
        _ => {}
    }
}
