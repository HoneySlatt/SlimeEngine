//! Scene files, each cooked into the engine's binary encoding of its document
//! (`docs/adr/0095-cooked-scene-files.md`), once its layout is read without the types of its values
//! and checked against what the cook makes. They are cooked last, for their tables name any asset.

use std::collections::HashMap;

use slime_assets::{AssetId, AssetKind};
use slime_world::{SceneError, SceneOutline};

use super::{Cooking, Importer, NewAsset, relative};
use crate::cook::CookError;
use crate::gltf_import::lexical;
use crate::scan::{Source, saving_path};

/// The version of what the cooker makes of a scene file: raised whenever the same file would give
/// other bytes, so that every scene file is cooked again.
const VERSION: u32 = 1;

/// The importer of scene files (`docs/adr/0089-scenes-and-prefabs.md`).
pub(crate) struct SceneFiles;

impl Importer for SceneFiles {
    fn extensions(&self) -> &'static [&'static str] {
        &["scene"]
    }

    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
        let files = read_files(sources, cooking)?;
        check_tables(&files, cooking)?;
        check_parts(&files, cooking)?;
        refuse_cycles(&files, cooking)?;
        for file in &files {
            let bytes = slime_serialize::encode(&file.text)
                .map_err(|error| file.source.refused(error.to_string()))?;
            let mut needs: Vec<AssetId> = Vec::new();
            for asset in &file.outline.assets {
                if !needs.contains(&asset.id) {
                    needs.push(asset.id);
                }
            }
            let asset = NewAsset {
                id: file.source.id,
                kind: AssetKind::SCENE_FILE,
                extension: "scenefile",
                version: VERSION,
                settings: &[],
                content: &bytes,
                needs,
                whole: &|cooked| cooked == bytes,
            };
            cooking.add(file.source, asset, || Ok(bytes.clone()))?;
        }
        Ok(())
    }
}

/// A scene file, and what checking it read.
struct SceneFile<'s> {
    source: &'s Source,
    text: String,
    outline: SceneOutline,
}

/// Reads and checks each scene file's layout, without the types of its values
/// ([`slime_world::outline`]).
fn read_files<'s>(
    sources: &[&'s Source],
    cooking: &Cooking<'_>,
) -> Result<Vec<SceneFile<'s>>, CookError> {
    sources
        .iter()
        .map(|&source| {
            if saving_path(&source.path).exists() {
                return Err(source.refused(
                    "a save of it was cut, and its files may not be of one save: open it in the \
                     editor, which ends the save"
                        .to_owned(),
                ));
            }
            let text = source.text()?;
            let name = cooking.relative(&source.path);
            let outline = slime_world::outline(&name, &text).map_err(|error| {
                source.refused(match error {
                    SceneError::File { error, .. } => error.to_string(),
                    error => error.to_string(),
                })
            })?;
            Ok(SceneFile {
                source,
                text,
                outline,
            })
        })
        .collect()
}

/// The error of the scene file `source`, wrong at `line`, where its layout says one.
fn refused_at(source: &Source, line: Option<usize>, reason: &str) -> CookError {
    let line = line.map_or_else(String::new, |line| format!("line {line}: "));
    source.refused(format!("{line}{reason}"))
}

/// Checks the table of each of `files` against what the cook makes: each asset one that the cook
/// makes, each prefab a scene. The path that a table gives an asset, which differs from its
/// source's, is a warning.
fn check_tables(files: &[SceneFile<'_>], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
    let ours: HashMap<AssetId, &Source> = files
        .iter()
        .map(|file| (file.source.id, file.source))
        .collect();
    for SceneFile {
        source, outline, ..
    } in files
    {
        let directory = source.path.parent().unwrap_or(cooking.root);
        for asset in &outline.assets {
            let (kind, actual) = match (cooking.manifest.get(asset.id), ours.get(&asset.id)) {
                (Some(entry), _) => (entry.kind.clone(), entry.source.clone()),
                (None, Some(file)) => (AssetKind::SCENE_FILE, cooking.relative(&file.path)),
                (None, None) => {
                    return Err(refused_at(
                        source,
                        asset.line,
                        &format!(
                            "the asset `{}`, {}, is {}",
                            asset.name,
                            asset.id,
                            cooking.missing(asset.id)
                        ),
                    ));
                }
            };
            if let Some(path) = &asset.path {
                let given = relative(&lexical(cooking.root), &lexical(&directory.join(path)));
                if given != actual {
                    let warning = format!(
                        "the table gives the asset `{}` the path `{path}`, where its source is \
                         `{actual}`",
                        asset.name
                    );
                    cooking.warn(source, asset.line, &warning);
                }
            }
            if kind.is_scene() {
                continue;
            }
            if let Some(entity) = outline
                .entities
                .iter()
                .find(|entity| entity.prefab == Some(asset.id))
            {
                return Err(refused_at(
                    source,
                    entity.line,
                    &format!(
                        "`{}` places the asset `{}`, a {kind}, where a scene goes",
                        entity.id, asset.name
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Checks the parts of the levels among `files` (`docs/adr/0362-levels-of-several-files.md`): each a
/// scene file that says nothing but entities, of one level, which nothing places; and an ID, or a
/// former identity, of one entity in all the files of a level.
fn check_parts(files: &[SceneFile<'_>], cooking: &Cooking<'_>) -> Result<(), CookError> {
    let ours: HashMap<AssetId, &SceneFile<'_>> =
        files.iter().map(|file| (file.source.id, file)).collect();
    let path = |file: &SceneFile<'_>| cooking.relative(&file.source.path);
    // The level of each part.
    let mut levels: HashMap<AssetId, &SceneFile<'_>> = HashMap::new();
    for level in files {
        let entities = |file: &'_ SceneFile<'_>| -> Vec<(String, Option<usize>)> {
            let entities = file.outline.entities.iter();
            entities
                .map(|entity| (entity.id.clone(), entity.line))
                .collect()
        };
        let mut held: HashMap<String, &SceneFile<'_>> = HashMap::new();
        if !level.outline.parts.is_empty() {
            held.extend(entities(level).into_iter().map(|(id, _)| (id, level)));
        }
        for part in &level.outline.parts {
            let refused = |reason: String| Err(refused_at(level.source, part.line, &reason));
            let Some(file) = ours.get(&part.scene).copied() else {
                return refused(format!(
                    "the part `{}` is not a scene file: a glTF scene is a prefab",
                    part.id
                ));
            };
            if file.outline.whole {
                return refused(format!(
                    "the part `{}`, {}, says something of a root or has parts of its own, where a \
                     part of a level holds entities alone",
                    part.id,
                    path(file)
                ));
            }
            if let Some(other) = levels.insert(part.scene, level) {
                return refused(format!(
                    "the part `{}`, {}, is a part of {} already, where a file is of one level: \
                     what several share is a prefab",
                    part.id,
                    path(file),
                    path(other)
                ));
            }
            for (id, line) in entities(file) {
                if let Some(other) = held.insert(id.clone(), file) {
                    return Err(refused_at(
                        file.source,
                        line,
                        &format!(
                            "{} holds an entity `{id}` already, where an ID is of one entity in \
                             all the files of a level",
                            path(other)
                        ),
                    ));
                }
            }
        }
        check_former(level, &held, &ours, cooking)?;
    }
    for file in files {
        for entity in &file.outline.entities {
            if let Some(level) = entity.prefab.and_then(|prefab| levels.get(&prefab)) {
                return Err(refused_at(
                    file.source,
                    entity.line,
                    &format!(
                        "`{}` places a part of {}, where a file is a part of a level or a prefab",
                        entity.id,
                        path(level)
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Checks that no identity that an entity of `level` had is another's, in all its files: `held` says
/// which holds each entity. Each file is checked by itself as it is read.
fn check_former(
    level: &SceneFile<'_>,
    held: &HashMap<String, &SceneFile<'_>>,
    ours: &HashMap<AssetId, &SceneFile<'_>>,
    cooking: &Cooking<'_>,
) -> Result<(), CookError> {
    if level.outline.parts.is_empty() {
        return Ok(());
    }
    let parts = level.outline.parts.iter();
    let files = std::iter::once(level).chain(parts.map(|part| ours[&part.scene]));
    let mut had: HashMap<&str, (&str, &SceneFile<'_>)> = HashMap::new();
    for file in files {
        for entity in &file.outline.entities {
            for former in &entity.former {
                let lives = held.get(former).map(|&other| (former.as_str(), other));
                let other = had.insert(former, (&entity.id, file));
                if let Some((other, its)) = lives.or(other) {
                    return Err(refused_at(
                        file.source,
                        entity.line,
                        &format!(
                            "`{}` had the identity `{former}`, which `{other}` of {} has or had: \
                             what named the one would name the other",
                            entity.id,
                            cooking.relative(&its.source.path)
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// A step of a walk of the placements of scene files: a file, the files that it places or has for
/// parts with the lines that say it, and how many of them the walk took.
type Step = (AssetId, Vec<(AssetId, Option<usize>)>, usize);

/// Refuses scene files that place each other, through their prefabs: where a walk of the placements
/// from the first file, in their order, first meets a file that it went through, at the line of the
/// placement that the cycle takes from that file.
fn refuse_cycles(files: &[SceneFile<'_>], cooking: &Cooking<'_>) -> Result<(), CookError> {
    let ours: HashMap<AssetId, &SceneFile<'_>> =
        files.iter().map(|file| (file.source.id, file)).collect();
    // The placements of a file that place another file: each prefab, and the line; and its parts,
    // whose placements are the level's.
    let placements = |id: AssetId| -> Vec<(AssetId, Option<usize>)> {
        let outline = &ours[&id].outline;
        let parts = outline.parts.iter().map(|part| (part.scene, part.line));
        let placed = outline.entities.iter();
        placed
            .filter_map(|entity| Some((entity.prefab?, entity.line)))
            .chain(parts)
            .filter(|(prefab, _)| ours.contains_key(prefab))
            .collect()
    };
    // Files whose walk ended, and those that the walk goes through.
    let mut done: Vec<AssetId> = Vec::new();
    for file in files {
        if done.contains(&file.source.id) {
            continue;
        }
        // Each file the walk goes through, its placements, and how many it took.
        let mut walk: Vec<Step> = vec![(file.source.id, placements(file.source.id), 0)];
        while let Some(top) = walk.len().checked_sub(1) {
            let Some(&(prefab, _)) = walk[top].1.get(walk[top].2) else {
                done.push(walk[top].0);
                walk.pop();
                continue;
            };
            walk[top].2 += 1;
            if let Some(start) = walk.iter().position(|(id, _, _)| *id == prefab) {
                let (first, taken, count) = &walk[start];
                let line = taken[count - 1].1;
                let names: Vec<String> = walk[start..]
                    .iter()
                    .map(|(id, _, _)| *id)
                    .chain([prefab])
                    .map(|id| cooking.relative(&ours[&id].source.path))
                    .collect();
                return Err(refused_at(
                    ours[first].source,
                    line,
                    &format!("scene files that place each other: {}", names.join(" → ")),
                ));
            }
            if !done.contains(&prefab) {
                walk.push((prefab, placements(prefab), 0));
            }
        }
    }
    Ok(())
}
