//! Image files, each cooked into a texture for each role that materials read it in, or into one of
//! colors if none reads it.

use std::collections::HashMap;
use std::path::PathBuf;

use slime_assets::{AssetId, AssetKind, CookedTexture};

use super::{Cooking, Importer, NewAsset};
use crate::cook::CookError;
use crate::gltf_import::lexical;
use crate::ids::texture_id;
use crate::image::{self, ImageKind};
use crate::scan::Source;
use crate::texture::{TextureRole, cook_texture};

/// The version of what the cooker makes of an image: raised whenever the same image would give
/// other bytes, a change of filter, of encoder settings or of the encoder's version, so that every
/// texture is cooked again.
pub(crate) const VERSION: u32 = 2;

/// The extension of cooked textures.
pub(crate) const COOKED_EXTENSION: &str = "ktx2";

/// The importer of the image files of one kind.
pub(crate) struct Images(pub(crate) ImageKind);

impl Importer for Images {
    fn extensions(&self) -> &'static [&'static str] {
        self.0.extensions()
    }

    fn cook(&self, sources: &[&Source], cooking: &mut Cooking<'_>) -> Result<(), CookError> {
        for source in sources {
            let roles = cooking
                .requests
                .get(&source.id)
                .cloned()
                .unwrap_or_else(|| vec![TextureRole::Color]);
            let bytes = source.read()?;
            for role in roles {
                let asset = NewAsset {
                    id: texture_id(source.id, role),
                    kind: AssetKind::TEXTURE,
                    extension: COOKED_EXTENSION,
                    version: VERSION,
                    settings: &[role.tag()],
                    content: &bytes,
                    needs: Vec::new(),
                    whole: &|bytes| CookedTexture::from_ktx2(bytes).is_ok(),
                };
                cooking.add(source, asset, || {
                    let image =
                        image::decode(self.0, &bytes).map_err(|error| CookError::Image {
                            path: source.path.clone(),
                            source: error,
                        })?;
                    Ok(cook_texture(&image, role).to_ktx2())
                })?;
            }
        }
        Ok(())
    }
}

/// The ID of each image file among `sources`, by its path with `.` and `..` resolved, as a glTF
/// file names one.
pub(crate) fn ids(sources: &[Source]) -> HashMap<PathBuf, AssetId> {
    sources
        .iter()
        .filter(|source| ImageKind::of(&source.path).is_some())
        .map(|source| (lexical(&source.path), source.id))
        .collect()
}
