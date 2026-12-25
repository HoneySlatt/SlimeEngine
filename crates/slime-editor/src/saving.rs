//! A level's files saved as one: all of them, or none
//! (`docs/adr/0383-a-level-of-several-files-saved-whole-through-a-record-beside-it.md`).
//!
//! No system changes several files at once. A save of more than one writes a *record* beside the
//! level first, `zone.scene.writing`: what each file held and what it is to hold. Before the record
//! is there, every file is as it was; from then on every file becomes what the record says, in this
//! save, or at the next one or the next start if a crash or a refusal of the system cut it.
//! [`finish`] does it for all three, and does nothing twice.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use slime_reflect::Reflect;
use slime_serialize::Mode;

use crate::editor::EditError;
use crate::level::write_whole;

/// The version of the record's format, its first key.
const VERSION: u64 = 1;

/// The word that ends the name of a file withdrawn from a level, `north.scene.withdrawn`.
const WITHDRAWN: &str = "withdrawn";

/// A file that a save changes.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Change {
    pub(crate) file: PathBuf,
    /// What it holds before; none for a file that is made.
    pub(crate) before: Option<String>,
    /// What it is to hold; none for a file that is withdrawn, which is set aside.
    pub(crate) after: Option<String>,
}

/// What a save is about to do to the disk, which a test refuses to see it cut there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Operation<'f> {
    /// Writing the record, whole or not at all.
    Record(&'f Path),
    /// Writing a file, whole or not at all.
    Write(&'f Path),
    /// Setting a file aside.
    Withdraw(&'f Path),
    /// Removing the record.
    Forget(&'f Path),
}

/// Lets each operation of a save happen, or gives the error that it meets instead.
pub(crate) type Guard<'g> = &'g mut dyn FnMut(Operation<'_>) -> io::Result<()>;

/// The guard of every save but a test's.
pub(crate) fn free(_: Operation<'_>) -> io::Result<()> {
    Ok(())
}

/// How far [`finish`] went.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Finished {
    /// The files that wait, and why: the system refused to write them, or to remove the record,
    /// which stays.
    pub(crate) waiting: Vec<(PathBuf, String)>,
    /// The files that it wrote or withdrew.
    pub(crate) changed: Vec<PathBuf>,
}

/// The document of a record.
#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(name = "Saving")]
struct Record {
    version: u64,
    files: Vec<RecordFile>,
}

/// A file of a record.
#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(name = "SavingFile")]
struct RecordFile {
    /// Its path from the record's directory, with `/`.
    path: String,
    before: Option<String>,
    after: Option<String>,
}

/// The version alone of a record of any version.
#[derive(Clone, Debug, PartialEq, Reflect)]
#[reflect(name = "SavingVersion")]
struct Version {
    version: u64,
}

/// Writes `changes`, the files of the level `level`, all or none: with an error, every file is as
/// it was; without one, each is written, or waits for the next save or the next start, as
/// [`Finished::waiting`] says. The caller finished a record that waited, and checked that each file
/// holds what `changes` says before.
///
/// # Errors
///
/// [`EditError::Io`] for the record, or the only file, that cannot be written.
pub(crate) fn save(
    level: &Path,
    changes: &[Change],
    guard: Guard<'_>,
) -> Result<Finished, EditError> {
    // One file is written whole or not at all by itself.
    if let [
        Change {
            file,
            after: Some(after),
            ..
        },
    ] = changes
    {
        guard(Operation::Write(file))
            .and_then(|()| write_whole(file, after.as_bytes()))
            .map_err(|error| EditError::Io {
                path: file.clone(),
                error,
            })?;
        return Ok(Finished {
            waiting: Vec::new(),
            changed: vec![file.clone()],
        });
    }
    if changes.is_empty() {
        return Ok(Finished::default());
    }
    let record = slime_cook::scan::saving_path(level);
    let failed = |error: io::Error| EditError::Io {
        path: record.clone(),
        error,
    };
    let files = changes
        .iter()
        .map(|change| {
            Ok(RecordFile {
                path: from_beside(&record, &change.file)?,
                before: change.before.clone(),
                after: change.after.clone(),
            })
        })
        .collect::<io::Result<Vec<_>>>()
        .map_err(failed)?;
    let text = slime_serialize::write_as(&Record {
        version: VERSION,
        files,
    })
    .map_err(|error| failed(io::Error::other(error.to_string())))?;
    guard(Operation::Record(&record))
        .and_then(|()| write_whole(&record, text.as_bytes()))
        .map_err(failed)?;
    finish(level, guard)
}

/// Ends the save of the level `level` that its record says is under way, if there is one: each file
/// that still holds what it held before takes what it is to hold, and the record is removed once
/// each does. A file that the system refuses to write waits, the others written, and the record
/// stays.
///
/// # Errors
///
/// [`EditError::Record`], nothing touched, for a record that does not read, or of a later version,
/// and for a file that holds neither what it held before the save nor what it was to hold after:
/// another program changed it since. [`EditError::Io`] when the record or a file cannot be read.
pub(crate) fn finish(level: &Path, guard: Guard<'_>) -> Result<Finished, EditError> {
    let record = slime_cook::scan::saving_path(level);
    let Some(text) = text_of(&record)? else {
        return Ok(Finished::default());
    };
    let wrong = |reason: String| EditError::Record {
        record: record.clone(),
        reason,
    };
    let mut left = Vec::new();
    for change in changes_of(&record, &text).map_err(wrong)? {
        let now = text_of(&change.file)?;
        if now == change.after {
            continue;
        }
        if now != change.before {
            // Withdrawn while it held what the editor wrote: it is another's now, and stays.
            if change.after.is_none() {
                continue;
            }
            return Err(wrong(format!(
                "{} changed since, and holds neither what it held before that save nor what it was \
                 to hold: put it back as it was, or move the record away, which gives up the save",
                change.file.display()
            )));
        }
        left.push(change);
    }
    let mut finished = Finished::default();
    for Change { file, after, .. } in left {
        let done = match after {
            Some(after) => {
                guard(Operation::Write(&file)).and_then(|()| write_whole(&file, after.as_bytes()))
            }
            None => guard(Operation::Withdraw(&file))
                .and_then(|()| slime_files::set_aside(&file, WITHDRAWN).map(drop)),
        };
        match done {
            Ok(()) => finished.changed.push(file),
            Err(error) => finished.waiting.push((file, error.to_string())),
        }
    }
    if finished.waiting.is_empty() {
        let forgotten =
            guard(Operation::Forget(&record)).and_then(|()| slime_files::remove(&record));
        if let Err(error) = forgotten {
            finished.waiting.push((record, error.to_string()));
        }
    }
    Ok(finished)
}

/// What the record `text`, in the file `record`, says is to change, or why it cannot be followed.
fn changes_of(record: &Path, text: &str) -> Result<Vec<Change>, String> {
    let (Version { version }, _) = slime_serialize::read_as(text, Mode::Lenient)
        .map_err(|error| format!("it does not read: {error}"))?;
    if version > VERSION {
        return Err(format!(
            "it is of version {version}, later than {VERSION}, the last that this editor reads: open \
             the level with the editor that wrote it"
        ));
    }
    let (Record { files, .. }, _) = slime_serialize::read_as(text, Mode::Strict)
        .map_err(|error| format!("it does not read: {error}"))?;
    let directory = record.parent().unwrap_or(Path::new(""));
    files
        .into_iter()
        .map(|file| {
            // A record comes with a folder, which anyone may have made: it writes a level's files,
            // and no other.
            let level_s = file.path.ends_with(".scene") || file.path.ends_with(".scene.meta");
            let path = Path::new(&file.path);
            let relative = path
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::ParentDir));
            if !level_s || !relative {
                return Err(format!("`{}` is not a file of a level", file.path));
            }
            Ok(Change {
                file: directory.join(path),
                before: file.before,
                after: file.after,
            })
        })
        .collect()
}

/// The path of `file` from the directory of `beside`, with `/`.
fn from_beside(beside: &Path, file: &Path) -> io::Result<String> {
    let directory = beside.parent().unwrap_or(Path::new(""));
    let path = file.strip_prefix(directory).map_err(io::Error::other)?;
    let parts = path.components().map(|part| part.as_os_str().to_str());
    let parts: Option<Vec<&str>> = parts.collect();
    let parts = parts.ok_or_else(|| {
        io::Error::other(format!("the name of {} is not Unicode", file.display()))
    })?;
    Ok(parts.join("/"))
}

/// The text of the file `path`; none if it is not there.
pub(crate) fn text_of(path: &Path) -> Result<Option<String>, EditError> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(EditError::Io {
            path: path.to_owned(),
            error,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A level whose lamp goes from its own file to the north's while a gate comes back, which no
    /// order of writes does safely, whose east is made and whose west is withdrawn, each with its
    /// metadata; its texts have what a notation must escape.
    struct Level {
        directory: PathBuf,
        changes: Vec<Change>,
    }

    impl Level {
        fn new(test: &str) -> Self {
            let directory =
                std::env::temp_dir().join(format!("slime-saving-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&directory);
            fs::create_dir_all(directory.join("parts")).expect("a directory of the test's own");
            let text = |text: &str| Some(text.to_owned());
            let changes = [
                (
                    "yard.scene",
                    text("# é \"yard\"\nlamp\r\n"),
                    text("gate\n\\\n"),
                ),
                ("parts/north.scene", text("gate\n"), text("lamp\n")),
                ("east.scene.meta", None, text("id\n")),
                ("east.scene", None, text("")),
                ("west.scene", text("bench\n"), None),
                ("west.scene.meta", text("id\n"), None),
            ];
            let changes = changes.map(|(name, before, after)| Change {
                file: directory.join(name),
                before,
                after,
            });
            let level = Self {
                directory,
                changes: changes.to_vec(),
            };
            for Change { file, before, .. } in &level.changes {
                if let Some(before) = before {
                    fs::write(file, before).expect("written");
                }
            }
            level
        }

        fn file(&self) -> PathBuf {
            self.directory.join("yard.scene")
        }

        fn record(&self) -> PathBuf {
            self.directory.join("yard.scene.writing")
        }

        /// Whether the files hold every text from before the save, and every one from after it.
        fn held(&self) -> (bool, bool) {
            let hold = |text: fn(&Change) -> &Option<String>| {
                let mut changes = self.changes.iter();
                changes.all(|each| text_of(&each.file).expect("readable") == *text(each))
            };
            (hold(|each| &each.before), hold(|each| &each.after))
        }
    }

    impl Drop for Level {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }

    /// A guard that lets `count` operations happen and refuses every one after them, as a program
    /// stopped does nothing more.
    fn stopped_after(mut count: usize) -> impl FnMut(Operation<'_>) -> io::Result<()> {
        move |_| match count {
            0 => Err(io::Error::other("stopped")),
            _ => {
                count -= 1;
                Ok(())
            }
        }
    }

    #[test]
    fn a_save_stopped_at_any_operation_is_none_or_whole_at_the_next_start() {
        let (mut old, mut new) = (0, 0);
        // The record, six files, and the record again.
        for stop in 0..=8 {
            let level = Level::new("stopped");
            let saved = save(&level.file(), &level.changes, &mut stopped_after(stop));
            assert_eq!(level.record().exists(), (1..8).contains(&stop), "{stop}");
            match &saved {
                Err(EditError::Io { path, .. }) => assert_eq!(*path, level.record(), "{stop}"),
                saved => {
                    let waiting = saved.as_ref().expect("saved").waiting.len();
                    // The files left, or the record alone.
                    let left = if stop == 7 {
                        1
                    } else {
                        7usize.saturating_sub(stop)
                    };
                    assert_eq!(waiting, left, "{stop}");
                }
            }
            // The next start, itself stopped at each of its operations before one ends.
            for again in 0..8 {
                let _ = finish(&level.file(), &mut stopped_after(again));
            }
            let ended = finish(&level.file(), &mut free).expect("finished");
            assert_eq!(ended, Finished::default(), "nothing left to do");
            match level.held() {
                (true, false) => old += 1,
                (false, true) => new += 1,
                other => panic!("stopped after {stop} operations, a mix: {other:?}"),
            }
            assert!(!level.record().exists());
        }
        assert_eq!((old, new), (1, 8), "the record's writing alone decides");
    }

    #[test]
    fn a_file_refused_alone_waits_and_the_others_are_written() {
        for refused in 0..6 {
            let level = Level::new("refused");
            let kept = level.changes[refused].file.clone();
            let mut guard = |operation: Operation<'_>| match operation {
                Operation::Write(file) | Operation::Withdraw(file) if file == kept => {
                    Err(io::Error::other("in use"))
                }
                _ => Ok(()),
            };
            let saved = save(&level.file(), &level.changes, &mut guard).expect("saved");
            assert_eq!(saved.waiting, [(kept.clone(), "in use".to_owned())]);
            assert_eq!(saved.changed.len(), 5);
            let ended = finish(&level.file(), &mut free).expect("finished");
            assert_eq!(ended.changed, [kept]);
            assert_eq!(level.held(), (false, true));
        }
    }

    #[test]
    fn any_of_the_changes_that_a_power_cut_kept_are_finished() {
        for kept in 0_u32..1 << 6 {
            let level = Level::new("cut");
            save(&level.file(), &level.changes, &mut stopped_after(1)).expect("the record alone");
            for (index, Change { file, after, .. }) in level.changes.iter().enumerate() {
                match after {
                    _ if kept & 1 << index == 0 => {}
                    Some(after) => fs::write(file, after).expect("written"),
                    None => fs::remove_file(file).expect("removed"),
                }
            }
            finish(&level.file(), &mut free).expect("finished");
            assert_eq!(level.held(), (false, true), "{kept:06b}");
        }
    }

    #[test]
    fn a_file_withdrawn_is_kept_aside_and_one_changed_since_stays() {
        let level = Level::new("withdrawn");
        save(&level.file(), &level.changes, &mut free).expect("saved");
        let aside = level.directory.join("west.scene.withdrawn");
        assert_eq!(fs::read_to_string(aside).expect("kept"), "bench\n");

        let level = Level::new("changed-since");
        save(&level.file(), &level.changes, &mut stopped_after(1)).expect("the record alone");
        let west = level.directory.join("west.scene");
        fs::write(&west, "another's\n").expect("written");
        finish(&level.file(), &mut free).expect("finished");
        assert_eq!(fs::read_to_string(west).expect("kept"), "another's\n");
        assert!(!level.record().exists());
    }

    #[test]
    fn a_folder_moved_is_finished_and_a_file_changed_since_stops_it_untouched() {
        let level = Level::new("moved");
        save(&level.file(), &level.changes, &mut stopped_after(2)).expect("the record and a file");
        let moved = level.directory.with_extension("elsewhere");
        let _ = fs::remove_dir_all(&moved);
        fs::rename(&level.directory, &moved).expect("moved");
        let there = Level {
            changes: level
                .changes
                .iter()
                .map(|each| Change {
                    file: moved.join(each.file.strip_prefix(&level.directory).expect("within")),
                    ..each.clone()
                })
                .collect(),
            directory: moved,
        };
        let north = there.directory.join("parts/north.scene");
        fs::write(&north, "another's\n").expect("changed since");
        let error = finish(&there.file(), &mut free).expect_err("refused");
        let said = error.to_string();
        assert!(
            said.contains("north.scene") && said.contains("yard.scene.writing"),
            "{said}"
        );
        assert!(there.record().exists());
        assert!(
            !there.directory.join("east.scene").exists(),
            "nothing touched"
        );
        fs::write(&north, "gate\n").expect("put back");
        finish(&there.file(), &mut free).expect("finished");
        assert_eq!(there.held(), (false, true));
    }

    #[test]
    fn a_record_that_cannot_be_followed_is_refused_and_left() {
        let level = Level::new("wrong");
        let file = |path: &str| {
            let files = vec![RecordFile {
                path: path.to_owned(),
                before: None,
                after: Some("text".to_owned()),
            }];
            let record = Record {
                version: VERSION,
                files,
            };
            slime_serialize::write_as(&record).expect("written")
        };
        for (text, why) in [
            (String::new(), "does not read"),
            ("not a record".to_owned(), "does not read"),
            (
                "version = 2\nmore = []\n".to_owned(),
                "version 2, later than 1",
            ),
            ("version = 1\nmore = []\n".to_owned(), "does not read"),
            (file("/etc/yard.scene"), "not a file of a level"),
            (file("../.profile"), "not a file of a level"),
        ] {
            fs::write(level.record(), &text).expect("written");
            let error = finish(&level.file(), &mut free).expect_err("refused");
            assert!(error.to_string().contains(why), "{text}: {error}");
            assert_eq!(fs::read_to_string(level.record()).expect("left"), text);
        }
        assert_eq!(level.held(), (true, false));
    }

    #[test]
    fn a_save_of_one_file_or_none_makes_no_record() {
        let level = Level::new("one");
        let mut seen = Vec::new();
        let mut guard = |operation: Operation<'_>| {
            seen.push(format!("{operation:?}"));
            Ok(())
        };
        save(&level.file(), &level.changes[..1], &mut guard).expect("saved");
        save(&level.file(), &[], &mut guard).expect("nothing to save");
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert!(seen[0].starts_with("Write("), "{seen:?}");
        assert_eq!(
            fs::read_to_string(level.file()).expect("read"),
            "gate\n\\\n"
        );
    }
}
