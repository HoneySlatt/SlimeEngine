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

/// The ID of each image file that [`Images`] cooks, by its path with `.` and `..` resolved, as a
/// glTF file names one. An image that another importer takes, `leaves.atlas.png` for one of
/// `atlas.png`, is none: it gives no texture.
pub(crate) fn ids(cooking: &Cooking<'_>) -> HashMap<PathBuf, AssetId> {
    let images = |source: &&Source| {
        let extension = cooking.cooker.source_extension(&source.path);
        extension.is_some_and(|extension| {
            ImageKind::ALL
                .iter()
                .any(|kind| kind.extensions().contains(&extension))
        })
    };
    cooking
        .sources
        .iter()
        .filter(images)
        .map(|source| (lexical(&source.path), source.id))
        .collect()
}
