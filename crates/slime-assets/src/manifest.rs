//! The manifest: the list of what was cooked for a game, which the game reads first.

use std::collections::BTreeMap;

use crate::AssetId;
use crate::bytes::{Reader, Writer};
use crate::error::CookedError;
use crate::kind::AssetKind;

/// The name of the manifest's file, in a directory of cooked data.
pub const MANIFEST_FILE: &str = "manifest";

/// The four bytes a manifest starts with, then the version of its format.
const MAGIC: &[u8; 4] = b"SLMF";
/// The version of the manifest's format; a change of format changes it. A new kind of asset does not:
/// the format writes the kinds by their names.
const VERSION: u32 = 2;

/// What the manifest says of one cooked asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestEntry {
    /// Its kind.
    pub kind: AssetKind,
    /// The name of its cooked file, in the directory of cooked data: ASCII letters, digits, `-`,
    /// `_` and `.`, not starting with `.`, so that it never names a file outside that directory. A
    /// name that a system reserves, as `NUL` on Windows, is refused when the file is read, as not a
    /// file.
    pub file: String,
    /// The size of that file, in bytes.
    pub size: u64,
    /// The assets it needs to be loaded: the textures of a material, for example.
    pub needs: Vec<AssetId>,
    /// The source file it was cooked from, relative to the directory of sources, with `/` between
    /// directories: for messages only, never to find the asset.
    pub source: String,
}

impl ManifestEntry {
    /// Whether `name` may be the name of a cooked file, as [`ManifestEntry::file`] says.
    pub fn is_file_name(name: &str) -> bool {
        !name.starts_with('.')
            && !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    }
}

/// The list of what was cooked for a game: every cooked asset by its ID, in the order of the IDs.
///
/// Its file, [`MANIFEST_FILE`], is binary: four bytes, `SLMF`, and the version of the format (4
/// bytes), then the count of its kinds (4 bytes) and the name of each, in the order of their bytes,
/// then the count of entries (4 bytes) and each entry, its ID (16 bytes), the index of its kind among
/// those names (4 bytes), its size (8 bytes), its file and its source, and the IDs it needs (a count
/// of 4 bytes and 16 bytes each). A text is a length of 4 bytes and as many bytes of UTF-8; every
/// number is little-endian.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    entries: BTreeMap<AssetId, ManifestEntry>,
}

impl Manifest {
    /// An empty manifest.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lists `entry` as the asset `id`, in place of what was listed for it.
    pub fn insert(&mut self, id: AssetId, entry: ManifestEntry) {
        self.entries.insert(id, entry);
    }

    /// What the manifest says of the asset `id`, if it lists it.
    pub fn get(&self, id: AssetId) -> Option<&ManifestEntry> {
        self.entries.get(&id)
    }

    /// Every entry, in the order of the IDs.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (AssetId, &ManifestEntry)> {
        self.entries.iter().map(|(&id, entry)| (id, entry))
    }

    /// How many assets it lists.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it lists none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The manifest's file, which [`Manifest::from_bytes`] reads back: the same manifest always
    /// gives the same bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        // The kinds in the order of their names, each with its index.
        let mut kinds: BTreeMap<&str, usize> = self
            .entries
            .values()
            .map(|entry| (entry.kind.name(), 0))
            .collect();
        for (index, kind) in kinds.values_mut().enumerate() {
            *kind = index;
        }
        let mut writer = Writer::new(MAGIC, VERSION);
        writer.count(kinds.len());
        for kind in kinds.keys() {
            writer.text(kind);
        }
        writer.count(self.entries.len());
        for (&id, entry) in &self.entries {
            writer.id(id);
            writer.count(kinds[entry.kind.name()]);
            writer.u64(entry.size);
            writer.text(&entry.file);
            writer.text(&entry.source);
            writer.count(entry.needs.len());
            for &need in &entry.needs {
                writer.id(need);
            }
        }
        writer.finish()
    }

    /// The manifest that `bytes`, a file of [`Manifest::to_bytes`], holds.
    ///
    /// # Errors
    ///
    /// [`CookedError::Version`] if another version of the format wrote it, and
    /// [`CookedError::Malformed`] if it is not a manifest, is cut short, names a kind by what is not a
    /// kind's name ([`AssetKind::named`]), or a cooked file by what is not the name of a file of its
    /// directory ([`ManifestEntry::file`]). A kind that the program does not know is no error.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, CookedError> {
        let mut reader = Reader::open(bytes, MAGIC, VERSION, "manifest")?;
        let mut kinds: Vec<AssetKind> = Vec::new();
        // A name takes at least 5 bytes.
        for _ in 0..reader.count(5)? {
            let kind = AssetKind::read(&reader.text()?).ok_or_else(|| {
                reader.malformed(&format!("its kind {} has no kind's name", kinds.len()))
            })?;
            if kinds.last().is_some_and(|last| last.name() >= kind.name()) {
                return Err(reader.malformed(&format!("the kind `{kind}` is out of its order")));
            }
            kinds.push(kind);
        }
        let mut manifest = Self::new();
        // An entry takes at least 41 bytes: its file's name has one byte or more, its source may have
        // none.
        for _ in 0..reader.count(41)? {
            let id = reader.id()?;
            let index = reader.u32()?;
            let kind = kinds.get(index as usize).cloned().ok_or_else(|| {
                reader.malformed(&format!(
                    "asset {id} is of its kind {index}, and it names {}",
                    kinds.len()
                ))
            })?;
            let size = reader.u64()?;
            let file = reader.text()?;
            if !ManifestEntry::is_file_name(&file) {
                return Err(reader.malformed(&format!(
                    "asset {id} is in `{file}`, which is not the name of a file of its directory"
                )));
            }
            let source = reader.text()?;
            let needs = (0..reader.count(16)?)
                .map(|_| reader.id())
                .collect::<Result<_, _>>()?;
            manifest.insert(
                id,
                ManifestEntry {
                    kind,
                    file,
                    size,
                    needs,
                    source,
                },
            );
        }
        reader.finish()?;
        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest() -> Manifest {
        let mut manifest = Manifest::new();
        for (id, file, kind) in [
            (7, "b.ktx2", AssetKind::TEXTURE),
            (3, "a.ktx2", AssetKind::TEXTURE),
            (5, "c.sound", AssetKind::named("a_game::sound")),
        ] {
            manifest.insert(
                AssetId::from_u128(id),
                ManifestEntry {
                    kind,
                    file: file.to_owned(),
                    size: 1000 + id as u64,
                    needs: vec![AssetId::from_u128(id + 1)],
                    source: format!("images/{file}.png"),
                },
            );
        }
        manifest
    }

    #[test]
    fn a_manifest_is_read_back_and_lists_its_assets_in_the_order_of_their_ids() {
        let manifest = manifest();
        let bytes = manifest.to_bytes();
        assert_eq!(Manifest::from_bytes(&bytes), Ok(manifest.clone()));
        let ids: Vec<u128> = manifest.iter().map(|(id, _)| id.as_u128()).collect();
        assert_eq!(ids, [3, 5, 7]);
        assert_eq!(
            manifest.get(AssetId::from_u128(7)).map(|e| e.size),
            Some(1007)
        );
        assert!(manifest.get(AssetId::from_u128(4)).is_none());
    }

    #[test]
    fn another_version_or_damaged_bytes_are_refused() {
        let mut bytes = manifest().to_bytes();
        bytes[4] = 1;
        assert_eq!(
            Manifest::from_bytes(&bytes),
            Err(CookedError::Version {
                what: "manifest".into(),
                found: 1,
                expected: 2
            })
        );
        let bytes = manifest().to_bytes();
        for cut in [0, 3, 12, bytes.len() - 1] {
            assert!(Manifest::from_bytes(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Manifest::from_bytes(&longer).is_err());
        assert_eq!(
            Manifest::from_bytes(&Manifest::new().to_bytes()),
            Ok(Manifest::new())
        );
    }

    /// The least that an entry takes: a file of one letter, no source, no need.
    #[test]
    fn the_smallest_entry_is_read_back() {
        let mut manifest = Manifest::new();
        manifest.insert(
            AssetId::from_u128(1),
            ManifestEntry {
                kind: AssetKind::MESH,
                file: "a".to_owned(),
                size: 0,
                needs: Vec::new(),
                source: String::new(),
            },
        );
        assert_eq!(Manifest::from_bytes(&manifest.to_bytes()), Ok(manifest));
    }

    /// A manifest's bytes: its kinds, then one entry of the kind `index`.
    fn bytes(kinds: &[&str], index: u32) -> Vec<u8> {
        let mut writer = Writer::new(MAGIC, VERSION);
        writer.count(kinds.len());
        for kind in kinds {
            writer.text(kind);
        }
        writer.count(1);
        writer.id(AssetId::from_u128(1));
        writer.u32(index);
        writer.u64(0);
        writer.text("a.cooked");
        writer.text("a");
        writer.count(0);
        writer.finish()
    }

    #[test]
    fn the_names_of_kinds_are_checked() {
        let kind = |kinds: &[&str], index| {
            Manifest::from_bytes(&bytes(kinds, index)).map(|manifest| {
                let (_, entry) = manifest.iter().next().expect("one entry");
                entry.kind.clone()
            })
        };
        // A kind that no code of the program declares is listed as any other.
        assert_eq!(
            kind(&["a_game::sound", "mesh"], 0),
            Ok(AssetKind::named("a_game::sound"))
        );
        assert_eq!(kind(&["a_game::sound", "mesh"], 1), Ok(AssetKind::MESH));
        for (kinds, index, reason) in [
            (&["mesh"][..], 1, "is of its kind 1, and it names 1"),
            (&["mesh\n"], 0, "its kind 0 has no kind's name"),
            (&["mesh", "mesh"], 0, "out of its order"),
            (&["mesh", "a"], 0, "out of its order"),
        ] {
            let error = kind(kinds, index).expect_err(reason).to_string();
            assert!(error.contains(reason), "{error}");
        }
    }
}
