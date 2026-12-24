//! The interface's documents, style sheets, themes and tables of shortcuts: each a document of KDL
//! cooked as its text, its syntax and limits checked, so that an error in it keeps its line; its
//! types are left to `uwui`, which reads it, as a scene file's are left to the world
//! (`docs/adr/0241-every-document-of-uwui-in-kdl-read-by-its-own-reader.md`).

use slime_assets::AssetKind;

use super::{Cooking, Importer, NewAsset};
use crate::cook::CookError;
use crate::scan::{Source, has_extension};

/// The version of what the cooker makes of the interface's documents: raised whenever the same file
/// would give other bytes, so that every one is cooked again.
const VERSION: u32 = 3;

/// The importer of the interface's documents of one kind.
pub(crate) struct Documents {
    kind: AssetKind,
    /// The extension of its documents of KDL, then the one of those in TOML, which uwui read before
    /// its documents were KDL: a file of it is refused by its name, rather than left aside unseen.
    extensions: &'static [&'static str; 2],
    /// Why a document in TOML is refused.
    toml_refused: &'static str,
}

/// Style sheets (`docs/adr/0141-style-sheets-and-themes.md`).
pub(crate) const STYLE_SHEETS: Documents = Documents {
    kind: AssetKind::STYLE_SHEET,
    extensions: &["style.kdl", "style"],
    toml_refused: "a style sheet of TOML, which the interface no longer reads: a style sheet is \
                   KDL, in a file `.style.kdl`",
};

/// Themes (`docs/adr/0141-style-sheets-and-themes.md`).
pub(crate) const THEMES: Documents = Documents {
    kind: AssetKind::THEME,
    extensions: &["theme.kdl", "theme"],
    toml_refused: "a theme of TOML, which the interface no longer reads: a theme is KDL, in a file \
                   `.theme.kdl`, its values in groups of their kinds",
};

/// Tables of shortcuts (`docs/adr/0142-input-and-focus.md`).
pub(crate) const SHORTCUTS: Documents = Documents {
    kind: AssetKind::SHORTCUTS,
    extensions: &["keys.kdl", "keys"],
    toml_refused: "a table of shortcuts of TOML, which the interface no longer reads: a table of \
                   shortcuts is KDL, in a file `.keys.kdl`, each scope a node `scope`",
};

impl Importer for Documents {
    fn extensions(&self) -> &'static [&'static str] {
        self.extensions
    }

    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
        let [kdl, _] = self.extensions;
        for source in sources {
            if !has_extension(&source.path, kdl) {
                return Err(source.refused(self.toml_refused));
            }
            let text = source.text()?;
            uwui_kdl::read(&text).map_err(|error| source.refused(error.to_string()))?;
            let asset = NewAsset {
                id: source.id,
                kind: self.kind.clone(),
                extension: kdl,
                version: VERSION,
                settings: &[],
                content: text.as_bytes(),
                needs: Vec::new(),
                whole: &|bytes| bytes == text.as_bytes(),
            };
            cooking.add(source, asset, || Ok(text.as_bytes().to_vec()))?;
        }
        Ok(())
    }
}
