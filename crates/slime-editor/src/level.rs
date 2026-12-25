//! The level that the editor changes: a scene file, or several, opened into a world and written
//! back with their comments (`docs/adr/0134-the-editors-core.md`,
//! `docs/adr/0383-a-level-of-several-files-saved-whole-through-a-record-beside-it.md`).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use slime_assets::AssetId;
use slime_serialize::keep_comments_among;
use slime_world::{PersistentId, SceneLibrary, SetAside, World, upgrade_scene};

use crate::editor::{EditError, Saved};
use crate::saving::{self, Change, Guard, text_of};

/// The table of a scene file that holds its entities.
const ENTITIES: &str = "entities";

/// A level opened: its scene files, its own by the path given and by its whole path, and the key
/// that its scene is spawned under.
pub(crate) struct Level {
    /// The level's asset ID, which its metadata file gives.
    pub(crate) id: AssetId,
    pub(crate) file: PathBuf,
    pub(crate) whole: PathBuf,
    pub(crate) key: String,
    /// The files that hold it on the disk, its own first, as the editor last read or wrote them.
    pub(crate) files: Vec<LevelFile>,
}

/// One of the files of a level, as the editor last read or wrote it.
#[derive(Clone, Debug)]
pub(crate) struct LevelFile {
    /// The asset ID of its scene.
    pub(crate) scene: AssetId,
    pub(crate) file: PathBuf,
    /// Its text, whose comments the editor keeps.
    pub(crate) text: String,
    /// What the world wrote of it then, in a level of several files: while the world writes the
    /// same, nothing that it holds changed, and it is not written, whoever wrote it and however.
    /// None where the world could not write it.
    written: Option<String>,
}

impl LevelFile {
    pub(crate) fn new(scene: AssetId, file: PathBuf, text: String) -> Self {
        Self {
            scene,
            file,
            text,
            written: None,
        }
    }
}

/// A file as writing the level now would leave it.
#[derive(Debug)]
struct Draft {
    file: LevelFile,
    /// Whether that changes it.
    changed: bool,
}

/// The level's files as writing it now would leave them, and what they cannot hold.
#[derive(Debug)]
struct Drafts {
    files: Vec<Draft>,
    left_out: Vec<SetAside>,
}

impl Level {
    /// Opens the scene file `file` into `world`, as [`Level::open_as`] does, and the parts that it
    /// names, with the texts that they hold.
    pub(crate) fn open(
        world: &mut World,
        scenes: &mut SceneLibrary,
        file: &Path,
        key: &str,
    ) -> Result<Self, EditError> {
        let text = read(file)?;
        of_this_layout(file, &text)?;
        let id = id_of(file)?;
        let mut files = vec![LevelFile::new(id, file.to_owned(), text)];
        for (scene, part) in parts_of(file, &files[0].text)? {
            let text = read(&part)?;
            of_this_layout(&part, &text)?;
            files.push(LevelFile::new(scene, part, text));
        }
        Self::open_as(world, scenes, key, files)
    }

    /// Opens a level into `world` as if `files` held what they say, texts of the layout now, the
    /// level's own first, spawned under `key`, the prefabs that it places resolved through
    /// `scenes`.
    pub(crate) fn open_as(
        world: &mut World,
        scenes: &mut SceneLibrary,
        key: &str,
        files: Vec<LevelFile>,
    ) -> Result<Self, EditError> {
        let own = files.first().expect("a level has a file of its own");
        let (id, file) = (own.scene, own.file.clone());
        hold(scenes, &files);
        let scene = scenes
            .resolve(world.registry(), id)
            .map_err(EditError::Scene)?;
        world
            .spawn_scene(key, &scene)
            .map_err(|error| EditError::Spawn(Box::new(error)))?;
        let mut level = Self {
            id,
            whole: whole(&file),
            file,
            key: key.to_owned(),
            files,
        };
        level.take_what_the_world_writes(world);
        Ok(level)
    }

    /// The texts are those of `world` as it is: what it writes of each is what they are compared
    /// with from now on.
    pub(crate) fn take_what_the_world_writes(&mut self, world: &mut World) {
        // One file is written whenever it is asked.
        if self.files.len() == 1 {
            return;
        }
        // A world that cannot be written says so when it is saved.
        let written = self.root(world).and_then(|root| {
            let written = world.write_scene(root).map_err(EditError::Write)?;
            Ok(written)
        });
        let Ok(written) = written else {
            return;
        };
        let mut parts = written.parts;
        for (index, file) in self.files.iter_mut().enumerate() {
            file.written = if index == 0 {
                Some(written.text.clone())
            } else {
                let part = parts.iter_mut().find(|part| part.scene == file.scene);
                part.map(|part| std::mem::take(&mut part.text))
            };
        }
    }

    fn root(&self, world: &World) -> Result<slime_world::Entity, EditError> {
        let id = PersistentId::new([self.key.as_str()]);
        world.find(&id).ok_or(EditError::NoLevel(id))
    }

    /// The directory of the level's own file, from which its parts' paths start.
    pub(crate) fn directory(&self) -> &Path {
        self.file.parent().unwrap_or(Path::new(""))
    }

    /// The path of `file`, one of the level's, from the level's directory, with `/`.
    pub(crate) fn path_of(&self, file: &Path) -> String {
        let path = file.strip_prefix(self.directory()).unwrap_or(file);
        let parts = path.components().map(|part| match part {
            Component::Normal(part) => part.to_string_lossy(),
            other => other.as_os_str().to_string_lossy(),
        });
        parts.collect::<Vec<_>>().join("/")
    }

    /// The files of the level as `world` has it, its own first, each with its scene and its path:
    /// those of the parts that steps added since it was last written, too.
    fn places(&self, world: &World) -> Vec<(AssetId, PathBuf)> {
        let parts = world.parts(&self.key).map(|part| {
            let known = self.files.iter().find(|file| file.scene == part.scene);
            let file = known.map_or_else(
                || self.directory().join(part.path.unwrap_or(part.id)),
                |known| known.file.clone(),
            );
            (part.scene, file)
        });
        std::iter::once((self.id, self.file.clone()))
            .chain(parts)
            .collect()
    }

    /// The files of the level as `world` has it, for people: those of its last writing, and those
    /// that steps added since.
    pub(crate) fn paths(&self, world: &World) -> Vec<PathBuf> {
        let places = self.places(world).into_iter();
        places.map(|(_, file)| file).collect()
    }

    /// Whether the level can have a file at `path`, relative to its own and written with `/`,
    /// beside those that it has: a scene file within the level's directory, whose name no other
    /// has, on a system that tells no capital from a small letter too. It does not look at the
    /// disk, so that a step that added the file is played again once the file is there.
    pub(crate) fn takes_file(&self, world: &World, path: &str) -> Result<(), String> {
        let name = path.strip_suffix(".scene").unwrap_or_default();
        let plain = |part: &str| {
            !part.is_empty()
                && !part.starts_with(['.', ' '])
                && !part.ends_with(['.', ' '])
                && part
                    .chars()
                    .all(|c| !c.is_control() && !r#"\:*?"<>|"#.contains(c))
        };
        if !name.split('/').all(plain) {
            return Err(format!(
                "`{path}` is not the path of a scene file within the level's directory: \
                 `north.scene`, `parts/north.scene`"
            ));
        }
        let taken = |file: &Path| self.path_of(file).to_lowercase() == path.to_lowercase();
        if self.paths(world).iter().any(|file| taken(file)) {
            return Err(format!("the level has the file `{path}` already"));
        }
        Ok(())
    }

    /// The level's files as writing it from `world` would leave them, without writing it.
    fn drafts(&self, world: &mut World) -> Result<Drafts, EditError> {
        let root = self.root(world)?;
        let places = self.places(world);
        let several = places.len() > 1 || self.files.len() > 1;
        let written = world.write_scene(root).map_err(EditError::Write)?;
        let mut texts = vec![written.text];
        texts.extend(written.parts.into_iter().map(|part| part.text));
        let files = places.into_iter().zip(texts).map(|((scene, file), text)| {
            let known = self.files.iter().find(|known| known.scene == scene);
            // One file is written as asked, whatever changed.
            if several
                && let Some(known) = known
                && known.written.as_ref() == Some(&text)
            {
                return Draft {
                    file: known.clone(),
                    changed: false,
                };
            }
            let before = known.map_or("", |known| known.text.as_str());
            let others = self.files.iter().filter(|other| other.scene != scene);
            let others: Vec<&str> = others.map(|other| other.text.as_str()).collect();
            Draft {
                file: LevelFile {
                    scene,
                    file,
                    text: keep_comments_among(before, &others, ENTITIES, &text),
                    written: several.then_some(text),
                },
                changed: true,
            }
        });
        Ok(Drafts {
            files: files.collect(),
            left_out: written.left_out,
        })
    }

    /// The files of the level as writing it from `world` would leave them, each with its scene and
    /// its text, its comments kept, without writing them.
    pub(crate) fn texts(&self, world: &mut World) -> Result<Vec<(AssetId, String)>, EditError> {
        let drafts = self.drafts(world)?.files.into_iter();
        Ok(drafts
            .map(|draft| (draft.file.scene, draft.file.text))
            .collect())
    }

    /// Takes the level as written from `world`, without writing it: what playing a journal again
    /// does where the editor wrote it.
    pub(crate) fn take_as_written(&mut self, world: &mut World) -> Result<(), EditError> {
        self.files = files_of(self.drafts(world)?);
        Ok(())
    }

    /// Takes the text that each file holds on the disk as the one that the editor wrote there last.
    pub(crate) fn read_again(&mut self, world: &mut World) -> Result<(), EditError> {
        for file in &mut self.files {
            file.text = read(&file.file)?;
        }
        self.take_what_the_world_writes(world);
        Ok(())
    }

    /// Writes the level back to its files from `world`, all of them or none ([`saving::save`]):
    /// those that changed. `ready` is called once nothing refuses it, before a save of several
    /// files.
    pub(crate) fn write(
        &mut self,
        world: &mut World,
        scenes: &mut SceneLibrary,
        ready: impl FnOnce() -> Result<(), EditError>,
        guard: Guard<'_>,
    ) -> Result<Saved, EditError> {
        // What the last save left to do, first: it may be of the files that this one changes.
        let before = saving::finish(&self.file, guard)?;
        if let Some((path, why)) = before.waiting.into_iter().next() {
            return Err(EditError::Io {
                path,
                error: io::Error::other(why),
            });
        }
        let drafts = self.drafts(world)?;
        let mut saved = Saved::default();
        let changes = self.changes(&drafts, &mut saved)?;
        if !saved.apart.is_empty() {
            self.still_reads(world, scenes, &drafts, &saved.apart)?;
        }
        if changes.len() > 1 {
            ready()?;
        }
        let finished = saving::save(&self.file, &changes, guard)?;
        saved.waiting = finished.waiting;
        let changed = changes.into_iter().map(|change| change.file);
        saved.files = changed
            .filter(|file| file.extension().is_none_or(|extension| extension != "meta"))
            .collect();
        saved.left_out.clone_from(&drafts.left_out);
        self.files = files_of(drafts);
        Ok(saved)
    }

    /// What writing `drafts` changes on the disk, each file as it is there now, with its metadata
    /// file for one made or withdrawn; `saved` takes the files that another program changed and
    /// that it leaves as they are.
    ///
    /// # Errors
    ///
    /// [`EditError::Changed`] for a file to change that is not what the editor last read or wrote,
    /// and [`EditError::Taken`] for a file to make whose place another has.
    fn changes(&self, drafts: &Drafts, saved: &mut Saved) -> Result<Vec<Change>, EditError> {
        let mut changes = Vec::new();
        for Draft {
            file: draft,
            changed,
        } in &drafts.files
        {
            let after = Some(draft.text.clone());
            let now = text_of(&draft.file)?;
            let known = self.files.iter().find(|known| known.scene == draft.scene);
            match known {
                Some(known) => {
                    let as_left = now.as_ref() == Some(&known.text);
                    match (changed, as_left) {
                        (true, false) => return Err(EditError::Changed(draft.file.clone())),
                        (false, false) => saved.apart.push(draft.file.clone()),
                        (true, true) if now != after => changes.push(Change {
                            file: draft.file.clone(),
                            before: now,
                            after,
                        }),
                        // One file is written as asked, though it holds the same.
                        (true, true) if self.files.len() == 1 && drafts.files.len() == 1 => {
                            changes.push(Change {
                                file: draft.file.clone(),
                                before: now,
                                after,
                            });
                        }
                        _ => {}
                    }
                }
                None => {
                    let metadata = slime_cook::scan::metadata_path(&draft.file);
                    let id = slime_cook::metadata::write(draft.scene);
                    for (file, after) in [(metadata, id), (draft.file.clone(), draft.text.clone())]
                    {
                        match text_of(&file)? {
                            Some(now) if now == after => {}
                            Some(_) => return Err(EditError::Taken(file)),
                            None => changes.push(Change {
                                file,
                                before: None,
                                after: Some(after),
                            }),
                        }
                    }
                }
            }
        }
        // The files of the parts that undoing took out of the level, which a step made: withdrawn
        // while they hold what the editor wrote there, and left to who changed them otherwise.
        let stays = |file: &&LevelFile| {
            let mut drafts = drafts.files.iter();
            drafts.any(|draft| draft.file.scene == file.scene)
        };
        for gone in self.files.iter().filter(|file| !stays(file)) {
            if text_of(&gone.file)?.as_ref() != Some(&gone.text) {
                saved.apart.push(gone.file.clone());
                continue;
            }
            let metadata = slime_cook::scan::metadata_path(&gone.file);
            for file in [gone.file.clone(), metadata] {
                if let Some(before) = text_of(&file)? {
                    changes.push(Change {
                        file,
                        before: Some(before),
                        after: None,
                    });
                }
            }
        }
        Ok(changes)
    }

    /// Refuses `drafts` when the level would not read with what the files `apart`, which another
    /// program changed and which are not written, hold now.
    fn still_reads(
        &self,
        world: &World,
        scenes: &mut SceneLibrary,
        drafts: &Drafts,
        apart: &[PathBuf],
    ) -> Result<(), EditError> {
        let mut files = Vec::with_capacity(drafts.files.len());
        for draft in &drafts.files {
            let mut file = draft.file.clone();
            if apart.contains(&file.file) {
                file.text = read(&file.file)?;
            }
            files.push(file);
        }
        hold(scenes, &files);
        let read = scenes.resolve(world.registry(), self.id);
        let editors: Vec<LevelFile> = drafts.files.iter().map(|each| each.file.clone()).collect();
        hold(scenes, &editors);
        match read {
            Ok(_) => Ok(()),
            Err(error) => Err(EditError::Disagrees {
                file: apart[0].clone(),
                error: Box::new(error),
            }),
        }
    }

    /// Compares the files of the disk with the level played again from a journal, which `world`
    /// holds: as the editor left them, or as writing the level now would, where a crash came
    /// between the two and the journal's mark, which it takes then. Gives whether it did.
    ///
    /// # Errors
    ///
    /// [`EditError::Changed`] for a file that holds neither, and that the steps changed since the
    /// level was written.
    pub(crate) fn meet_the_disk(&mut self, world: &mut World) -> Result<bool, EditError> {
        let mut as_left = true;
        for file in &self.files {
            as_left &= text_of(&file.file)?.as_ref() == Some(&file.text);
        }
        if as_left {
            return Ok(false);
        }
        let own = || EditError::Changed(self.file.clone());
        // What cannot be written was not.
        let drafts = self.drafts(world).map_err(|_| own())?;
        let (mut left, mut written) = (None, None);
        for Draft { file, .. } in drafts.files.iter().filter(|draft| draft.changed) {
            let now = text_of(&file.file)?;
            let known = self.files.iter().find(|known| known.scene == file.scene);
            if now.as_ref() != known.map(|known| &known.text) {
                left.get_or_insert_with(|| file.file.clone());
            }
            if now.as_ref() != Some(&file.text) {
                written.get_or_insert_with(|| file.file.clone());
            }
        }
        match (left, written) {
            // Nothing of the steps is at stake: another program changed the other files, which the
            // next save looks at.
            (None, _) => {
                tracing::warn!(
                    level = %self.file.display(),
                    "a file of the level changed apart from the editor, which shows it as its journal \
                     holds it: write the level, and open it again"
                );
                Ok(false)
            }
            (Some(_), None) => {
                self.files = files_of(drafts);
                Ok(true)
            }
            (Some(file), Some(_)) => Err(EditError::Changed(file)),
        }
    }
}

/// The files that writing `drafts` leaves.
fn files_of(drafts: Drafts) -> Vec<LevelFile> {
    drafts.files.into_iter().map(|draft| draft.file).collect()
}

/// Holds `files` in `scenes`, each under its asset ID and by its name.
fn hold(scenes: &mut SceneLibrary, files: &[LevelFile]) {
    for file in files {
        let name = file.file.file_name().map_or_else(
            || file.file.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        scenes.insert_file(file.scene, name, file.text.clone());
    }
}

/// The asset ID of the scene file `file`, which its metadata file gives.
pub(crate) fn id_of(file: &Path) -> Result<AssetId, EditError> {
    let metadata = slime_cook::scan::metadata_path(file);
    slime_cook::metadata::read(&read(&metadata)?).map_err(|error| EditError::Metadata {
        path: metadata,
        error,
    })
}

/// The files of the parts that the level `file` names, `text` its own, in their order, each with
/// its scene: at the path that the level's table of assets gives, where the metadata file there has
/// the part's ID, else the scene file of the level's directory that has it, as one moved since
/// does.
fn parts_of(file: &Path, text: &str) -> Result<Vec<(AssetId, PathBuf)>, EditError> {
    // Read a second time for its parts, which few levels have.
    if !text.contains("parts") {
        return Ok(Vec::new());
    }
    let outline =
        slime_world::outline(&file.display().to_string(), text).map_err(EditError::Scene)?;
    let directory = match file.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut parts = Vec::with_capacity(outline.parts.len());
    for part in outline.parts {
        let mut assets = outline.assets.iter();
        let path = assets.find_map(|asset| asset.path.as_ref().filter(|_| asset.id == part.scene));
        let there = path.map(|path| directory.join(path));
        let is_it = |file: &PathBuf| id_of(file).is_ok_and(|id| id == part.scene);
        let found = match there.filter(is_it) {
            Some(there) => Some(there),
            None => slime_cook::scan::scene_files(directory)
                .unwrap_or_default()
                .into_iter()
                .find(is_it),
        };
        let found = found.ok_or_else(|| EditError::NoPartFile {
            level: file.to_owned(),
            part: part.id.clone(),
            path: path.cloned(),
        })?;
        parts.push((part.scene, found));
    }
    Ok(parts)
}

/// The level that the scene file `file` is a part of, among the scene files of `sources`, if one
/// names it.
pub(crate) fn level_of_part(sources: &Path, file: &Path) -> Option<PathBuf> {
    let id = id_of(file).ok()?;
    let written = id.to_string();
    let scenes = slime_cook::scan::scene_files(sources).ok()?;
    scenes.into_iter().find(|level| {
        // A file that does not hold the ID, which most do not, is not read further.
        fs::read_to_string(level).is_ok_and(|text| {
            text.contains(&written)
                && slime_world::outline("", &text)
                    .is_ok_and(|outline| outline.parts.iter().any(|part| part.scene == id))
        })
    })
}

/// Refuses `text`, which the level's file `file` holds, if it is of an earlier layout: writing the
/// level would convert it, which the user did not ask for.
pub(crate) fn of_this_layout(file: &Path, text: &str) -> Result<(), EditError> {
    match upgrade_scene(&file.display().to_string(), text) {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err(EditError::EarlierLayout(file.to_owned())),
        Err(error) => Err(EditError::Scene(error)),
    }
}

/// Writes `bytes` to `file` whole or not at all ([`slime_files::write`]), as the editor writes every
/// file it keeps: a level, a journal's start, a layout, the keys, the speeds, the recent levels. A
/// file written whose directory cannot be synced is written, and the log says that a power cut may
/// bring back what it held before: an editor that took it as not written would refuse the level that
/// it wrote as changed by another program.
///
/// # Errors
///
/// When the file is not written, the file system's error.
pub(crate) fn write_whole(file: &Path, bytes: &[u8]) -> io::Result<()> {
    match slime_files::write(file, bytes) {
        Err(error) if error.is_written() => {
            tracing::warn!("{error}");
            Ok(())
        }
        written => written.map_err(io::Error::from),
    }
}

/// The whole path of the file `file`, without a link or a `..`, as a journal names its level; `file`
/// itself if it cannot be found.
pub(crate) fn whole(file: &Path) -> PathBuf {
    fs::canonicalize(file).unwrap_or_else(|_| file.to_owned())
}

/// The text of the file `path`.
pub(crate) fn read(path: &Path) -> Result<String, EditError> {
    fs::read_to_string(path).map_err(|error| EditError::Io {
        path: path.to_owned(),
        error,
    })
}
