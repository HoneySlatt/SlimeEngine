//! The kinds of cooked asset, each a name, so that a crate outside the engine has kinds of its own
//! (`docs/adr/0351-an-asset-kind-by-its-name-declared-by-its-importer.md`).

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A kind of cooked asset: its name, which the manifest writes beside each asset, and which
/// messages say.
///
/// Two kinds are the same when their names are. The engine's names are bare, `texture`; those of a
/// game or of another crate start with its name, `hunnawood::dialogue`, as the names of its types do
/// (`docs/adr/0080-reflection-and-serialization.md`). No list holds the kinds: a crate declares its
/// own with [`AssetKind::named`], reads its assets with
/// [`CookedAssets::load`](crate::CookedAssets::load), and gives the cooker what makes them
/// (`slime_cook::Importer`). A manifest may hold a kind that no code of the program knows: it is
/// listed by its name as any other.
///
/// ```
/// use slime_assets::AssetKind;
///
/// const DIALOGUE: AssetKind = AssetKind::named("hunnawood::dialogue");
/// assert_eq!(DIALOGUE.to_string(), "hunnawood::dialogue");
/// assert_ne!(DIALOGUE, AssetKind::TEXTURE);
/// ```
#[derive(Clone)]
pub struct AssetKind(Name);

/// A kind's name: written in a program, or read from a manifest, whose assets share it.
#[derive(Clone)]
enum Name {
    Written(&'static str),
    Read(Arc<str>),
}

impl AssetKind {
    /// A texture, in a KTX2 file ([`CookedTexture`](crate::CookedTexture)).
    pub const TEXTURE: Self = Self::named("texture");
    /// A mesh ([`CookedMesh`](crate::CookedMesh)).
    pub const MESH: Self = Self::named("mesh");
    /// A material ([`CookedMaterial`](crate::CookedMaterial)).
    pub const MATERIAL: Self = Self::named("material");
    /// A scene of a glTF file ([`CookedScene`](crate::CookedScene)).
    pub const SCENE: Self = Self::named("scene");
    /// A scene file, in the engine's binary encoding of documents, which a world reads
    /// (`docs/adr/0095-cooked-scene-files.md`).
    pub const SCENE_FILE: Self = Self::named("scene file");
    /// A style sheet of the interface, its text, a document of KDL, which `uwui` reads
    /// (`docs/adr/0141-style-sheets-and-themes.md`,
    /// `docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`).
    pub const STYLE_SHEET: Self = Self::named("style sheet");
    /// A theme of the interface, its text, a document of KDL, which `uwui` reads
    /// (`docs/adr/0141-style-sheets-and-themes.md`,
    /// `docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`).
    pub const THEME: Self = Self::named("theme");
    /// A table of the interface's shortcuts, its text, a document of KDL, which `uwui` reads
    /// (`docs/adr/0142-input-and-focus.md`,
    /// `docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`).
    pub const SHORTCUTS: Self = Self::named("table of shortcuts");

    /// The kind of this name: 1 to 64 printable characters of ASCII, no space first or last.
    ///
    /// # Panics
    ///
    /// If `name` is not such a name; while compiling, for a constant.
    pub const fn named(name: &'static str) -> Self {
        assert!(
            is_name(name),
            "a kind's name is 1 to 64 printable characters of ASCII, no space first or last"
        );
        Self(Name::Written(name))
    }

    /// The kind that a manifest names `name`, if it is a kind's name.
    pub(crate) fn read(name: &str) -> Option<Self> {
        is_name(name).then(|| Self(Name::Read(name.into())))
    }

    /// The kind's name.
    pub fn name(&self) -> &str {
        match &self.0 {
            Name::Written(name) => name,
            Name::Read(name) => name,
        }
    }

    /// Whether a world spawns the assets of this kind, and a scene file places them as prefabs:
    /// the scenes of glTF files, and scene files.
    pub fn is_scene(&self) -> bool {
        *self == Self::SCENE || *self == Self::SCENE_FILE
    }
}

/// Whether `name` is a kind's name, as [`AssetKind::named`] says.
const fn is_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 64 || bytes[0] == b' ' || bytes[bytes.len() - 1] == b' ' {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        if !matches!(bytes[index], b' '..=b'~') {
            return false;
        }
        index += 1;
    }
    true
}

impl PartialEq for AssetKind {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Eq for AssetKind {}

impl Hash for AssetKind {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name().hash(state);
    }
}

impl fmt::Display for AssetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl fmt::Debug for AssetKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AssetKind({self})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kind_read_from_a_manifest_is_the_one_of_its_name() {
        let read = AssetKind::read("scene file").expect("a name");
        assert_eq!(read, AssetKind::SCENE_FILE);
        assert!(read.is_scene() && AssetKind::SCENE.is_scene());
        assert!(!AssetKind::MESH.is_scene());
        assert_eq!(
            format!("{read}, {read:?}"),
            "scene file, AssetKind(scene file)"
        );
    }

    #[test]
    fn a_name_that_a_message_could_not_show_is_refused() {
        let long = "a".repeat(65);
        for name in ["", " mesh", "mesh ", "me\nsh", "é", &long] {
            assert!(AssetKind::read(name).is_none(), "{name:?}");
        }
        assert!(AssetKind::read(&long[..64]).is_some());
    }
}
