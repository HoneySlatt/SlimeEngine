//! What an importer is, and what the cook that runs it gives it: the one place where a kind of
//! asset is made (`docs/adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md`). The
//! engine's importers are the modules inside this one, each with the extensions of its source files,
//! the version of what it makes and the kinds that it cooks.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use slime_assets::{AssetId, AssetKind, Manifest, ManifestEntry};

use crate::cook::{CookError, Cooked};
use crate::scan::Source;
use crate::texture::TextureRole;

pub(crate) mod gltf;
pub(crate) mod images;
pub(crate) mod interface;
pub(crate) mod scene_files;

/// What cooks the source files of some extensions into assets, for a [`Cooker`](crate::Cooker) that
/// holds it: the engine's, or one of a game or of another crate, which adds a kind of asset so,
/// without a change of the engine.
///
/// ```
/// use slime_assets::{AssetKind, CookedAssets, CookedError};
/// use slime_cook::{CookError, Cooker, Cooking, Importer, NewAsset, Source};
///
/// /// A line of dialogue: its text.
/// const DIALOGUE: AssetKind = AssetKind::named("a_game::dialogue");
///
/// /// What makes one of a `.dialogue` file, without the spaces around it.
/// struct Dialogues;
///
/// impl Importer for Dialogues {
///     fn extensions(&self) -> &'static [&'static str] {
///         &["dialogue"]
///     }
///
///     fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
///         for source in sources {
///             let text = source.text()?;
///             let line = text.trim();
///             if line.is_empty() {
///                 return Err(source.refused("nothing is said"));
///             }
///             let asset = NewAsset {
///                 id: source.id,
///                 kind: DIALOGUE,
///                 extension: "dialogue",
///                 version: 1,
///                 settings: &[],
///                 content: line.as_bytes(),
///                 needs: Vec::new(),
///                 whole: &|bytes| bytes == line.as_bytes(),
///             };
///             cooking.add(source, asset, || Ok(line.as_bytes().to_vec()))?;
///         }
///         Ok(())
///     }
/// }
///
/// # let root = std::env::temp_dir().join(format!("slime-cook-doc-{}", std::process::id()));
/// # let (sources, output) = (root.join("sources"), root.join("cooked"));
/// # std::fs::create_dir_all(&sources)?;
/// std::fs::write(sources.join("hello.dialogue"), "  Who goes there?\n")?;
/// Cooker::new().with(Dialogues).cook(&sources, &output)?;
///
/// // In the game, which does not link the cooker.
/// let assets = CookedAssets::open(&output)?;
/// let (id, _) = assets.manifest().iter().find(|(_, entry)| entry.kind == DIALOGUE).unwrap();
/// let line = assets.load(id, DIALOGUE, |bytes| {
///     String::from_utf8(bytes).map_err(|_| CookedError::Malformed {
///         what: DIALOGUE.to_string().into(),
///         reason: "it is not UTF-8".to_owned(),
///     })
/// })?;
/// assert_eq!(line, "Who goes there?");
/// # std::fs::remove_dir_all(&root)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait Importer {
    /// The extensions of the source files that it imports, in lowercase, each compared without
    /// regard to case. One may hold a dot, `theme.kdl`; a file is of the longest that its name ends
    /// with. No other importer of the cooker has them.
    fn extensions(&self) -> &'static [&'static str];

    /// Cooks `sources`, every source file of its extensions, in the order of their paths, into
    /// assets that it gives to `cooking` ([`Cooking::add`]). It is not called without one.
    ///
    /// # Errors
    ///
    /// [`CookError::Refused`] for a source that it cannot cook ([`Source::refused`]), which ends the
    /// cook, and what `cooking` gives.
    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError>;
}

/// A cook under way, as the importers that it runs see it: what was cooked before them, and where
/// what they cook goes.
pub struct Cooking<'a> {
    /// The directory of sources.
    pub(crate) root: &'a Path,
    /// The directory of cooked data.
    pub(crate) output: &'a Path,
    /// Every source file of the cook, whatever its importer.
    pub(crate) sources: &'a [Source],
    /// What was cooked until now.
    pub(crate) manifest: Manifest,
    /// The roles that materials read each image file in, by its ID.
    pub(crate) requests: HashMap<AssetId, Vec<TextureRole>>,
    pub(crate) result: Cooked,
}

/// An asset that an importer makes of a source file, but for its bytes ([`Cooking::add`]).
pub struct NewAsset<'a> {
    /// Its ID: the source's, or one derived from it.
    pub id: AssetId,
    /// Its kind.
    pub kind: AssetKind,
    /// The extension of its cooked file, of the characters that
    /// [`ManifestEntry::file`] allows.
    pub extension: &'a str,
    /// The version of what the importer makes: raised whenever the same source would give other
    /// bytes, so that every asset of the kind is cooked again.
    pub version: u32,
    /// What else sets its bytes, such as a texture's role. Two assets of one kind made of the same
    /// `content` of one source must differ by it.
    pub settings: &'a [u8],
    /// What it is made of: the source's bytes, or what was read of them.
    pub content: &'a [u8],
    /// The assets that it needs to be loaded.
    pub needs: Vec<AssetId>,
    /// Whether the bytes found under its cooked file's name are whole: that its reader reads them, or
    /// that they are those it would be made of, where making them costs little. A file deleted,
    /// emptied or cut short, as a power cut or a full disk leaves one, is cooked again.
    pub whole: &'a dyn Fn(&[u8]) -> bool,
}

impl Cooking<'_> {
    /// Adds `asset`, cooked from `source`: `make` makes its bytes, unless its cooked file is in the
    /// output already, whole. The file is named by the BLAKE3 hash of the kind's name, the version,
    /// the settings, the source's ID and the content.
    ///
    /// # Errors
    ///
    /// The error of `make`, and [`CookError::Io`] if the cooked file cannot be written.
    pub fn add(
        &mut self,
        source: &Source,
        asset: NewAsset<'_>,
        make: impl FnOnce() -> Result<Vec<u8>, CookError>,
    ) -> Result<(), CookError> {
        let mut hasher = blake3::Hasher::new();
        hasher.update(asset.kind.name().as_bytes());
        hasher.update(&asset.version.to_le_bytes());
        hasher.update(asset.settings);
        hasher.update(&source.id.as_u128().to_le_bytes());
        hasher.update(asset.content);
        let file = format!("{}.{}", hasher.finalize().to_hex(), asset.extension);
        let path = self.output.join(&file);
        let size = match read_output(&path, None).filter(|bytes| (asset.whole)(bytes)) {
            Some(bytes) => {
                self.result.reused.push(asset.id);
                bytes.len()
            }
            None => {
                let bytes = make()?;
                write(&path, &bytes)?;
                self.result.cooked.push(asset.id);
                bytes.len()
            }
        };
        self.manifest.insert(
            asset.id,
            ManifestEntry {
                kind: asset.kind,
                file,
                size: size as u64,
                needs: asset.needs,
                source: self.relative(&source.path),
            },
        );
        Ok(())
    }

    /// Warns that `source` has something that its importer leaves out or doubts, at `line` if it can
    /// tell: the cook goes on, and gives it at its end ([`Cooked::warnings`]).
    pub fn warn(&mut self, source: &Source, line: Option<usize>, warning: &str) {
        let line = line.map_or_else(String::new, |line| format!("{line}:"));
        let path = self.relative(&source.path);
        self.result
            .warnings
            .push(format!("{path}:{line} {warning}"));
    }

    /// `path`, inside the sources, relative to them, as messages and the manifest say it.
    pub(crate) fn relative(&self, path: &Path) -> String {
        relative(self.root, path)
    }
}

impl Source {
    /// The file's bytes.
    ///
    /// # Errors
    ///
    /// [`CookError::Io`] if it cannot be read.
    pub fn read(&self) -> Result<Vec<u8>, CookError> {
        fs::read(&self.path).map_err(|source| CookError::Io {
            path: self.path.clone(),
            source,
        })
    }

    /// The file's text.
    ///
    /// # Errors
    ///
    /// [`CookError::Io`] if it cannot be read, and [`CookError::Refused`] if it is not UTF-8.
    pub fn text(&self) -> Result<String, CookError> {
        String::from_utf8(self.read()?).map_err(|_| self.refused("not UTF-8 text"))
    }

    /// The error of a source that cannot be cooked for `reason`, which says what is wrong and, where
    /// it can, at which line.
    pub fn refused(&self, reason: impl Into<String>) -> CookError {
        CookError::Refused {
            path: self.path.clone(),
            reason: reason.into(),
        }
    }
}

/// `path`, inside `root`, relative to it, with `/` between its directories on every platform.
pub(crate) fn relative(root: &Path, path: &Path) -> String {
    let inside = path.trim_prefix(root);
    inside
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Writes `bytes` to `path`, whole or not at all ([`slime_files::write`]). A file written whose
/// directory cannot be synced fails the cook too: the cooker reads the directories that it writes,
/// so one that refuses to be opened is broken, and a cook that failed is cooked again.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result<(), CookError> {
    slime_files::write(path, bytes).map_err(|error| CookError::Io {
        path: path.to_owned(),
        source: error.into(),
    })
}

/// The bytes of the file of the output at `path`, which the cooker reuses: `None` if it is not a
/// file, as a directory, a pipe or a device is not, or is not of `size` bytes when it is given, both
/// checked before it is read, or if it cannot be read; the cooker makes it again then.
pub(crate) fn read_output(path: &Path, size: Option<u64>) -> Option<Vec<u8>> {
    let metadata = fs::metadata(path).ok()?;
    let size = size.unwrap_or(metadata.len());
    if !metadata.is_file() || metadata.len() != size {
        return None;
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(size).read_to_end(&mut bytes))
        .ok()?;
    Some(bytes)
}
