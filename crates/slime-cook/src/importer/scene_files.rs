//! Scene files, each cooked into the engine's binary encoding of its document
//! (`docs/adr/0095-cooked-scene-files.md`), once its layout is read without the types of its values
//! and checked against what the cook makes. They are cooked last, for their tables name any asset.

use std::collections::HashMap;

use slime_assets::{AssetId, AssetKind};
use slime_world::{SceneError, SceneOutline};

use super::{Cooking, Importer, NewAsset, relative};
use crate::cook::CookError;
use crate::gltf_import::lexical;
use crate::scan::Source;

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

/// The error of the scene file `source`, wrong at `line`.
fn refused_at(source: &Source, line: usize, reason: &str) -> CookError {
    source.refused(format!("line {line}: {reason}"))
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
                    cooking.warn(source, Some(asset.line), &warning);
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

/// A step of a walk of the placements of scene files: a file, the files that it places with the
/// lines of those placements, and how many of them the walk took.
type Step = (AssetId, Vec<(AssetId, usize)>, usize);

/// Refuses scene files that place each other, through their prefabs: where a walk of the placements
/// from the first file, in their order, first meets a file that it went through, at the line of the
/// placement that the cycle takes from that file.
fn refuse_cycles(files: &[SceneFile<'_>], cooking: &Cooking<'_>) -> Result<(), CookError> {
    let ours: HashMap<AssetId, &SceneFile<'_>> =
        files.iter().map(|file| (file.source.id, file)).collect();
    // The placements of a file that place another file: each prefab, and the line.
    let placements = |id: AssetId| -> Vec<(AssetId, usize)> {
        ours[&id]
            .outline
            .entities
            .iter()
            .filter_map(|entity| Some((entity.prefab?, entity.line)))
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
