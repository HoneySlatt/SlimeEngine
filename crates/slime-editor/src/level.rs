//! The level that the editor changes: a scene file, opened into a world and written back with its
//! comments (`docs/adr/0134-the-editors-core.md`).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use slime_assets::AssetId;
use slime_serialize::keep_comments;
use slime_world::{PersistentId, SceneLibrary, SetAside, World, upgrade_scene};

use crate::editor::EditError;

/// A level opened: its scene file, by the path given and by its whole path, the key that its scene
/// is spawned under, and the text of its file as the editor last read or wrote it, whose comments it
/// keeps.
pub(crate) struct Level {
    /// The level's asset ID, which its metadata file gives.
    pub(crate) id: AssetId,
    pub(crate) file: PathBuf,
    pub(crate) whole: PathBuf,
    pub(crate) key: String,
    pub(crate) text: String,
}

impl Level {
    /// Opens the scene file `file` into `world`, as [`Level::open_as`] does with the file's text.
    pub(crate) fn open(
        world: &mut World,
        scenes: &mut SceneLibrary,
        file: &Path,
        key: &str,
    ) -> Result<Self, EditError> {
        let text = read(file)?;
        of_this_layout(file, &text)?;
        Self::open_as(world, scenes, file, key, text)
    }

    /// Opens the scene file `file` into `world` as if it held `text`, of the layout now, spawned
    /// under `key`, its asset ID read from its metadata file, and the prefabs that it places
    /// resolved through `scenes`. A level of several files is refused: the editor writes one file.
    pub(crate) fn open_as(
        world: &mut World,
        scenes: &mut SceneLibrary,
        file: &Path,
        key: &str,
        text: String,
    ) -> Result<Self, EditError> {
        let metadata = slime_cook::scan::metadata_path(file);
        let id =
            slime_cook::metadata::read(&read(&metadata)?).map_err(|error| EditError::Metadata {
                path: metadata.clone(),
                error,
            })?;
        let name = file.file_name().map_or_else(
            || file.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        scenes.insert_file(id, name, text.clone());
        let scene = scenes
            .resolve(world.registry(), id)
            .map_err(EditError::Scene)?;
        if scene.parts().len() > 0 {
            return Err(EditError::SeveralFiles(file.to_owned()));
        }
        world
            .spawn_scene(key, &scene)
            .map_err(|error| EditError::Spawn(Box::new(error)))?;
        Ok(Self {
            id,
            file: file.to_owned(),
            whole: whole(file),
            key: key.to_owned(),
            text,
        })
    }

    /// The text that writing the level from `world` gives, the comments of its text kept, and what
    /// the file cannot hold, without writing it.
    pub(crate) fn written(&self, world: &mut World) -> Result<(String, Vec<SetAside>), EditError> {
        let id = PersistentId::new([self.key.as_str()]);
        let root = world.find(&id).ok_or(EditError::NoLevel(id))?;
        let written = world.write_scene(root).map_err(EditError::Write)?;
        Ok((keep_comments(&self.text, &written.text), written.left_out))
    }

    /// Writes the level back to its file from `world`, whole or not at all, and returns what the
    /// file could not hold; refused if the file is not the text that the editor read or last wrote.
    pub(crate) fn write(&mut self, world: &mut World) -> Result<Vec<SetAside>, EditError> {
        if read(&self.file)? != self.text {
            return Err(EditError::Changed(self.file.clone()));
        }
        let (text, left_out) = self.written(world)?;
        write_whole(&self.file, text.as_bytes()).map_err(|error| EditError::Io {
            path: self.file.clone(),
            error,
        })?;
        self.text = text;
        Ok(left_out)
    }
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
