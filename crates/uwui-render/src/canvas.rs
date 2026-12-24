//! The canvas: boxes, their shadows, gradients and images, drawn in two dimensions over a target,
//! as an interface draws (`docs/adr/0137-the-canvas.md`).
//!
//! A [`Canvas`] is data alone: the items of a frame, in their order, each image named by its index
//! ([`ImageId`]) in the list of images given when it is drawn. A [`CanvasRenderer`] draws it over a
//! target, or clears the target first where it draws a window ([`Canvas::draw_window`]), with its
//! shader [`SHADER`] in two pipelines, one whose items lie over the target and one whose items
//! replace what it holds, a window's margins (`docs/adr/0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md`), the items read by their index from a
//! storage buffer, or from a texture where the device cannot read a storage buffer in both stages
//! of a pipeline, as WebGL2
//! (`docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md`). It
//! draws with wgpu, recording into its host's encoder
//! (`docs/adr/0244-the-engine-lends-its-device-through-a-guarded-door.md`).
//!
//! [`ImagePart`] and the writer of values as bytes, `push_f32s`, mirror `slime-render`'s:
//! `uwui-render` leaves the engine's repository with uwui, and cannot depend on its renderer
//! (`docs/adr/0244-the-engine-lends-its-device-through-a-guarded-door.md`).

use std::num::NonZeroU64;
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;

use slime_color::{LinearColor, linear_to_srgb};

use crate::gpu::{DrawContext, Error, within_checks, within_memory};

/// The canvas's shader, in WGSL, which [`CanvasRenderer::new`] compiles: `canvas.wgsl`, embedded in
/// the program when it is compiled. It reads the canvas's store through one function, `word`, which
/// the renderer appends to it as its device allows ([`ItemStore`]), so that the lines of an error
/// are those of this source.
pub const SHADER: &str = include_str!("canvas.wgsl");

/// `word` from a storage buffer ([`ItemStore::Buffer`]).
const READ_BUFFER: &str = include_str!("read_buffer.wgsl");

/// `word` from a texture ([`ItemStore::Texture`]).
const READ_TEXTURE: &str = include_str!("read_texture.wgsl");

/// The label of the canvas's shader, which a shader's error names ([`Error::Shader`]'s
/// `label`).
const SHADER_LABEL: &str = "canvas.wgsl";

/// The bytes of a word of the store, four 32-bit values: a texel of the store's texture.
const WORD_SIZE: u64 = 16;

/// The bytes of an item as the shader reads it: nine words.
const ITEM_SIZE: u64 = 9 * WORD_SIZE;
/// The bytes of the frame's values that the shader reads (`canvas.wgsl`'s `Frame`): the target's
/// size, whether colors are encoded, where the transforms start, and the window's edges and radii.
const FRAME_SIZE: u64 = 48;

/// The transforms of the plane that items name, after the items in the store, two words each:
/// the identity alone until uwui's first stage (`docs/debt.md`).
const TRANSFORMS: [[f32; 8]; 1] = [[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]];

/// The bytes of the transforms in the store.
const TRANSFORMS_SIZE: u64 = TRANSFORMS.len() as u64 * 2 * WORD_SIZE;

/// The width of the store's texture, in texels: the largest texture that every WebGL2 device
/// makes. `read_texture.wgsl`'s `STORE_ROW`.
const STORE_ROW: u32 = 2048;

/// The most items one canvas draws, on any device: past them, or past what a renderer's store holds
/// ([`CanvasRenderer::max_items`]), the last ones are left out, with a warning. A storage buffer of
/// items, 144 bytes an item, grows by powers of two up to 128 MiB, the largest that every device
/// of the engine's floor binds.
pub const MAX_CANVAS_ITEMS: usize = 1 << 19;

/// A rectangle of a target, in its pixels, from its top left corner, y down; fractions of a pixel
/// included.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PixelRect {
    /// The left edge.
    pub x: f32,
    /// The top edge.
    pub y: f32,
    /// The width; nothing is drawn where it is not above zero.
    pub width: f32,
    /// The height; nothing is drawn where it is not above zero.
    pub height: f32,
}

impl PixelRect {
    /// The rectangle of `width` × `height` pixels whose top left corner is (`x`, `y`).
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The rectangle of edges `edges`: left, top, right, bottom.
    fn from_edges([left, top, right, bottom]: [f32; 4]) -> Self {
        Self::new(left, top, right - left, bottom - top)
    }

    /// Its edges: left, top, right, bottom.
    fn edges(self) -> [f32; 4] {
        [self.x, self.y, self.x + self.width, self.y + self.height]
    }

    /// Whether it holds no pixel, or holds a value that is not finite.
    fn is_empty(self) -> bool {
        !(self.width > 0.0 && self.height > 0.0 && self.edges().iter().all(|edge| edge.is_finite()))
    }
}

/// The radii of a box's corners, in pixels: top left, top right, bottom right, bottom left. Each is
/// made no larger than half the box's shorter side.
pub type Radii = [f32; 4];

/// A box: a rectangle with rounded corners, filled, and bordered inside its edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasBox {
    /// Where it lies.
    pub rect: PixelRect,
    /// The radii of its corners.
    pub radii: Radii,
    /// Its fill, inside its border.
    pub fill: LinearColor,
    /// Its border's width, in pixels, inside its edges: none at 0. Its inner corners are rounded by
    /// the outer radii less the width.
    pub border_width: f32,
    /// Its border's color.
    pub border: LinearColor,
    /// The rectangle outside which it is not drawn; none for the whole target.
    pub clip: Option<PixelRect>,
}

/// A box filled with a gradient: a rectangle with rounded corners, its corners' colors mixed across
/// it, each point's the mix of the four by its place, as the target mixes colors: on their sRGB
/// encoding into an sRGB target or one of 8 bits a channel, as CSS mixes a gradient, linear into
/// one of floats (`docs/adr/0152-the-dev-overlay-on-the-engines-interface.md`). It has no border.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasGradient {
    /// Where it lies.
    pub rect: PixelRect,
    /// The radii of its corners.
    pub radii: Radii,
    /// Its corners' colors: top left, top right, bottom right, bottom left.
    pub corners: [LinearColor; 4],
    /// The rectangle outside which it is not drawn; none for the whole target.
    pub clip: Option<PixelRect>,
}

/// The shadow that a box casts, drawn under it: the box, moved, grown and blurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasShadow {
    /// The box that casts it.
    pub rect: PixelRect,
    /// The radii of the box's corners.
    pub radii: Radii,
    /// The shadow's color, its alpha its darkness where it is whole.
    pub color: LinearColor,
    /// How far the shadow lies from the box, in pixels, right and down.
    pub offset: [f32; 2],
    /// How far its edge fades, in pixels: twice the standard deviation of the Gaussian that
    /// blurs it, as CSS's `box-shadow` measures it; a sharp edge at 0.
    pub blur: f32,
    /// How much larger than the box the shadow is on each side, in pixels, before the blur;
    /// smaller where it is negative. Its corners' radii grow by as much, a square corner staying
    /// square, as CSS's `box-shadow` grows them.
    pub spread: f32,
    /// Whether the box that casts it is opaque and drawn over it next: the shadow is then drawn
    /// around the box alone, never under it, where nothing of it would show.
    pub covered: bool,
    /// The rectangle outside which it is not drawn; none for the whole target.
    pub clip: Option<PixelRect>,
}

/// A window that an interface draws itself, its frame's margins around it: its rounded rectangle,
/// filled with its color, the shadows that it casts into the margins, and what is drawn after it
/// kept within it ([`Canvas::draw_window`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasWindow<'a> {
    /// The window: the target less its margins, taken in the whole pixels that it covers whole.
    pub rect: PixelRect,
    /// The radii of its corners.
    pub radii: Radii,
    /// Its color, opaque, which fills it.
    pub background: LinearColor,
    /// The shadows that it casts, drawn in order, each over the one before: their boxes, radii and
    /// clips are the window's own and are not read.
    pub shadows: &'a [CanvasShadow],
    /// The whole target, its margins included, which is cleared.
    pub bounds: PixelRect,
}

/// The image that an [`ImageQuad`] draws: its index in the list of images that
/// [`CanvasRenderer::draw`] is given, `ImageId(0)` the first. A canvas holds no image: the same
/// canvas may be drawn with other images of the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageId(pub u32);

/// How an image's texels are drawn: the display list's own kinds. Of [`ImageKind::Coverage`], the
/// red of each texel is how much of it a shape covers, drawn in the quad's color, as a glyph is.
pub use uwui::display::ImageKind;

/// A part of an image, in fractions of the whole image's width and height, from its top left
/// corner; [`ImagePart::WHOLE`] is the whole image. What an [`ImageQuad`] shows of its image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImagePart {
    /// The part's left edge, from 0 at the image's left edge to 1 at its right.
    pub x: f32,
    /// The part's top edge, from 0 at the image's top edge to 1 at its bottom.
    pub y: f32,
    /// The part's width, positive, a fraction of the image's width.
    pub width: f32,
    /// The part's height, positive, a fraction of the image's height.
    pub height: f32,
}

impl ImagePart {
    /// The whole image.
    pub const WHOLE: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };
}

/// A part of an image drawn into a rectangle of the target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageQuad {
    /// Where it is drawn.
    pub rect: PixelRect,
    /// The image.
    pub image: ImageId,
    /// The part of the image drawn, read at its first level, its own texels, filtered between them:
    /// an image drawn much smaller than it is shows steps.
    pub part: ImagePart,
    /// How its texels are drawn.
    pub kind: ImageKind,
    /// The color of a coverage, or, of an image of colors, its alpha alone, which fades it.
    pub color: LinearColor,
    /// The rectangle outside which it is not drawn; none for the whole target.
    pub clip: Option<PixelRect>,
}

/// What an interface draws in a frame: boxes, shadows, gradients and images, in the order they are
/// added, each over what was added before it, each clipped to its rectangle
/// ([`CanvasRenderer::draw`]); a window first, if it draws one ([`Canvas::draw_window`]), the
/// target cleared with its color, every item after it kept within it. Coordinates are the target's
/// pixels, from its top left corner, y down. It is data alone: its images are named by their index
/// in the list given when it is drawn ([`ImageId`]).
#[derive(Debug, Default)]
pub struct Canvas {
    items: Vec<Item>,
    /// The image of each item, if it has one, beside it.
    item_images: Vec<Option<ImageId>>,
    /// The color that the target is cleared with before the items, straight; none where they are
    /// drawn over what it holds.
    clear: Option<LinearColor>,
    /// How many of the first items replace what lies under them rather than lie over it: the
    /// margins of a window drawn first ([`Canvas::draw_window`]).
    replacing: usize,
    /// The window that the items added since [`Canvas::draw_window`], or
    /// [`Canvas::keep_within`], lie within: its edges and its corners' radii.
    window: Option<([f32; 4], [f32; 4])>,
}

/// An item as the shader reads it.
#[derive(Clone, Copy, Debug)]
struct Item {
    quad: [f32; 4],
    shape: [f32; 4],
    radii: [f32; 4],
    /// The fill, or the shadow's or the quad's color, straight: not multiplied by its alpha, which
    /// [`store_bytes`] does, as the target mixes colors.
    color: [f32; 4],
    /// A box's border's color, straight; a shadow's exponents (`canvas.wgsl`).
    border: [f32; 4],
    uv: [f32; 4],
    clip: [f32; 4],
    widths: [f32; 4],
    /// What the item is, the index of its transform and that of its layer: the identity and the
    /// root's until Stage 7 (`docs/adr/0132-the-engines-ui-framework.md`); then [`MASKED`] for an
    /// item kept within the canvas's window, 0 otherwise.
    kind: [u32; 4],
}

const BOX: u32 = 0;
const SHADOW: u32 = 1;
const COVERAGE: u32 = 2;
const IMAGE: u32 = 3;
/// A gradient keeps its corners' colors in `color`, `border`, `uv` and `widths` (`canvas.wgsl`).
const GRADIENT: u32 = 4;
/// The flag of an item kept within the canvas's window and its rounded corners (`canvas.wgsl`).
const MASKED: u32 = 1;

/// No color.
const TRANSPARENT: LinearColor = LinearColor::rgba(0.0, 0.0, 0.0, 0.0);

/// A clip that holds every pixel.
const NO_CLIP: [f32; 4] = [-f32::MAX, -f32::MAX, f32::MAX, f32::MAX];

impl Canvas {
    /// An empty canvas.
    pub fn new() -> Self {
        Self::default()
    }

    /// Draws the box `shape`. A box of no pixel, or whose rectangle is not finite, draws nothing.
    pub fn draw_box(&mut self, shape: &CanvasBox) {
        if shape.rect.is_empty() {
            return;
        }
        let edges = shape.rect.edges();
        let width = shape.border_width.max(0.0);
        self.push(
            Item {
                quad: outward(edges),
                shape: edges,
                radii: radii(shape.radii, shape.rect),
                color: straight(shape.fill),
                border: straight(shape.border),
                uv: [0.0; 4],
                clip: clip(shape.clip),
                widths: [width, 0.0, 0.0, 0.0],
                kind: [BOX, 0, 0, 0],
            },
            None,
        );
    }

    /// Draws the gradient `shape`. A gradient of no pixel, or whose rectangle is not finite, draws
    /// nothing.
    pub fn draw_gradient(&mut self, shape: &CanvasGradient) {
        if shape.rect.is_empty() {
            return;
        }
        let edges = shape.rect.edges();
        let [top_left, top_right, bottom_right, bottom_left] = shape.corners.map(straight);
        self.push(
            Item {
                quad: outward(edges),
                shape: edges,
                radii: radii(shape.radii, shape.rect),
                color: top_left,
                border: top_right,
                uv: bottom_right,
                clip: clip(shape.clip),
                widths: bottom_left,
                kind: [GRADIENT, 0, 0, 0],
            },
            None,
        );
    }

    /// Draws the shadow `shadow`. A shadow of a box of no pixel, or that the spread leaves
    /// without one, draws nothing.
    ///
    /// The box blurred by a Gaussian is Raph Levien's approximation of it, whose error against the
    /// box blurred exactly, measured in the alpha of a shadow whose own is 1, is at most: 0.015 for
    /// a square of 24 pixels, its corners of 4, blurred by 8; 0.03 for a panel of 48 × 16, its
    /// corners of 6, blurred by 6; 0.04 for a box of 40 × 24 of corners of 12 and 0; 0.02 for a
    /// box of 8 pixels blurred by 12; and 0.06 for a circle of 32 pixels blurred by 10, the worst
    /// that the canvas's tests found, a blur nearing the radius. The blur also counts a pixel's
    /// own width, so that one of less than a pixel is drawn smooth; a blur of 0, or one that is not
    /// a number, draws a sharp edge, as a box's, and an infinite one nothing.
    ///
    /// A shadow [`covered`](CanvasShadow::covered) by its box is drawn as up to eight items around
    /// it, which never overlap: four strips outside the box and the squares of its corners, so that
    /// its pixels are the ring's alone, not the box's.
    pub fn draw_shadow(&mut self, shadow: &CanvasShadow) {
        let Some(item) = shadow_item(shadow) else {
            return;
        };
        let hole = inward(shadow.rect.edges());
        let [left, top, right, bottom] = item.quad;
        // Around a hole that the shadow's quad holds whole; drawn whole where its offset or its
        // spread takes the box out of it.
        let held = hole[0] < hole[2]
            && hole[1] < hole[3]
            && hole[0] >= left
            && hole[1] >= top
            && hole[2] <= right
            && hole[3] <= bottom;
        if shadow.covered && held {
            for piece in around(item.quad, hole, whole_radii(shadow.radii, hole)) {
                self.push(
                    Item {
                        clip: intersect(item.clip, piece),
                        ..item
                    },
                    None,
                );
            }
        } else {
            self.push(item, None);
        }
    }

    /// Draws `window` first, before every other item: clears the target with its color, draws its
    /// shadows around it, the first one replacing the color there, so that its margins hold the
    /// shadows alone, transparent beyond them, then its rounded corners; and keeps every item
    /// added after it within it, its corners rounded. Its fill costs nothing beyond the clear: only
    /// the margins and the squares of its corners are drawn. Its rect is taken in whole pixels,
    /// those that it covers whole, and its radii are rounded up to whole pixels, so that what its
    /// margins replace and what its corners draw again meet on whole pixels.
    ///
    /// A canvas that holds items already draws it over them: its color fills it whole, and its
    /// shadows lie over what its margins held.
    pub fn draw_window(&mut self, window: &CanvasWindow<'_>) {
        let rect = PixelRect::from_edges(inward(window.rect.edges()));
        if rect.is_empty() {
            return;
        }
        let first = self.items.is_empty();
        let edges = rect.edges();
        let corners = whole_radii(window.radii, edges);
        let bounds = window.bounds.edges();
        let pieces = around(bounds, edges, corners);
        if first {
            self.clear = Some(window.background);
            // The first shadow replaces the window's color in the margins; a transparent one where
            // it gives none or draws nothing.
            let transparent = CanvasShadow {
                rect,
                radii: corners,
                color: TRANSPARENT,
                offset: [0.0; 2],
                blur: 0.0,
                spread: 0.0,
                covered: true,
                clip: None,
            };
            let cast = window
                .shadows
                .first()
                .and_then(|shadow| {
                    shadow_item(&CanvasShadow {
                        rect,
                        radii: corners,
                        covered: true,
                        clip: None,
                        ..*shadow
                    })
                })
                .or_else(|| shadow_item(&transparent));
            if let Some(item) = cast {
                for piece in pieces {
                    self.push(
                        Item {
                            quad: piece,
                            clip: piece,
                            ..item
                        },
                        None,
                    );
                }
            }
            self.replacing = self.items.len();
        }
        let rest = if first {
            window.shadows.get(1..).unwrap_or_default()
        } else {
            window.shadows
        };
        for shadow in rest {
            self.draw_shadow(&CanvasShadow {
                rect,
                radii: corners,
                covered: true,
                clip: Some(window.bounds),
                ..*shadow
            });
        }
        let fill = CanvasBox {
            rect,
            radii: corners,
            fill: window.background,
            border_width: 0.0,
            border: TRANSPARENT,
            clip: None,
        };
        if first {
            // Its corners alone: the clear filled the rest.
            for corner in corner_squares(edges, corners) {
                self.draw_box(&CanvasBox {
                    clip: Some(PixelRect::from_edges(corner)),
                    ..fill
                });
            }
        } else {
            self.draw_box(&fill);
        }
        self.window = Some((edges, corners));
    }

    /// Keeps every item added after it within `rect` and its corners of these `radii`, as
    /// [`Canvas::draw_window`] keeps those of the window that it draws, rounded to the same whole
    /// pixels, and draws nothing itself: for a canvas drawn over the image of a window that
    /// another drew. Within a rectangle of no pixel, nothing is drawn.
    pub fn keep_within(&mut self, rect: PixelRect, radii: Radii) {
        let edges = inward(rect.edges());
        self.window = Some((edges, whole_radii(radii, edges)));
    }

    /// Draws a part of an image, the one that `quad.image` names in the list that the canvas is
    /// drawn with ([`CanvasRenderer::draw`]). A quad of no pixel draws nothing.
    pub fn draw_image(&mut self, quad: &ImageQuad) {
        if quad.rect.is_empty() {
            return;
        }
        let edges = quad.rect.edges();
        let kind = match quad.kind {
            ImageKind::Coverage => COVERAGE,
            ImageKind::Color => IMAGE,
            // A kind of image that uwui gained and that the canvas does not draw yet.
            _ => return,
        };
        self.push(
            Item {
                quad: edges,
                shape: edges,
                radii: [0.0; 4],
                color: straight(quad.color),
                border: [0.0; 4],
                uv: [
                    quad.part.x,
                    quad.part.y,
                    quad.part.x + quad.part.width,
                    quad.part.y + quad.part.height,
                ],
                clip: clip(quad.clip),
                widths: [0.0; 4],
                kind: [kind, 0, 0, 0],
            },
            Some(quad.image),
        );
    }

    /// How many items it draws.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether it draws nothing: no item, and no window's clear.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.clear.is_none()
    }

    /// Adds `item`, its quad cut down to the pixels that its clip holds in part: none, or a clip
    /// that is empty, and it is left out. An image's coordinates follow its quad's edges.
    fn push(&mut self, mut item: Item, image: Option<ImageId>) {
        if let Some((window, _)) = self.window {
            item.clip = intersect(item.clip, window);
            item.kind[3] = MASKED;
        }
        let [left, top, right, bottom] = item.quad;
        if !(item.clip[0] < item.clip[2] && item.clip[1] < item.clip[3]) {
            return;
        }
        let clip = outward(item.clip);
        let quad = [
            left.max(clip[0]),
            top.max(clip[1]),
            right.min(clip[2]),
            bottom.min(clip[3]),
        ];
        if !(quad[0] < quad[2] && quad[1] < quad[3]) {
            return;
        }
        if image.is_some() {
            let [u0, v0, u1, v1] = item.uv;
            let u = |x: f32| u0 + (u1 - u0) * (x - left) / (right - left);
            let v = |y: f32| v0 + (v1 - v0) * (y - top) / (bottom - top);
            item.uv = [u(quad[0]), v(quad[1]), u(quad[2]), v(quad[3])];
        }
        item.quad = quad;
        self.items.push(item);
        self.item_images.push(image);
    }

    /// The runs of items that one draw takes: those that read one image, or none, in a row, the
    /// items that replace what lies under them in runs of their own.
    fn batches(&self, count: usize) -> Vec<(std::ops::Range<usize>, Option<ImageId>)> {
        let mut batches: Vec<(std::ops::Range<usize>, Option<ImageId>)> = Vec::new();
        for (index, &image) in self.item_images[..count].iter().enumerate() {
            match batches.last_mut() {
                Some((range, batch))
                    if index != self.replacing
                        && (image.is_none() || *batch == image || batch.is_none()) =>
                {
                    range.end = index + 1;
                    if batch.is_none() {
                        *batch = image;
                    }
                }
                _ => batches.push((index..index + 1, image)),
            }
        }
        batches
    }
}

/// `color`, its components made no less than 0 and its alpha no more than 1.
fn straight(color: LinearColor) -> [f32; 4] {
    [
        color.r.max(0.0),
        color.g.max(0.0),
        color.b.max(0.0),
        color.a.clamp(0.0, 1.0),
    ]
}

/// `color`, straight, as the shader lays it over the target: multiplied by its alpha, and
/// sRGB-encoded first, each component no more than 1, if `encode`.
fn mixed(color: [f32; 4], encode: bool) -> [f32; 4] {
    let [r, g, b, alpha] = color;
    let value = |component: f32| {
        if encode {
            linear_to_srgb(component.min(1.0))
        } else {
            component
        }
    };
    [value(r) * alpha, value(g) * alpha, value(b) * alpha, alpha]
}

/// `radii`, each made no larger than half the shorter side of `rect`, and not negative: 0 where it
/// is not a number.
fn radii(radii: Radii, rect: PixelRect) -> [f32; 4] {
    let largest = rect.width.min(rect.height) / 2.0;
    radii.map(|radius| radius.max(0.0).min(largest))
}

fn clip(clip: Option<PixelRect>) -> [f32; 4] {
    clip.map_or(NO_CLIP, PixelRect::edges)
}

/// `edges` grown to whole pixels: those whose centre lies less than half a pixel outside them, and
/// which a shape or a clip that ends there covers in part, are then inside.
fn outward(edges: [f32; 4]) -> [f32; 4] {
    [
        edges[0].floor(),
        edges[1].floor(),
        edges[2].ceil(),
        edges[3].ceil(),
    ]
}

/// The item that draws `shadow` whole, over its box and three deviations around it; none for a
/// shadow that draws nothing.
fn shadow_item(shadow: &CanvasShadow) -> Option<Item> {
    let spread = shadow.spread;
    let rect = PixelRect::new(
        shadow.rect.x + shadow.offset[0] - spread,
        shadow.rect.y + shadow.offset[1] - spread,
        shadow.rect.width + 2.0 * spread,
        shadow.rect.height + 2.0 * spread,
    );
    if shadow.rect.is_empty() || rect.is_empty() || shadow.blur == f32::INFINITY {
        return None;
    }
    let sigma = shadow.blur.max(0.0) / 2.0;
    // Three deviations beyond the box, where the Gaussian leaves nothing to see.
    let reach = 3.0 * sigma;
    let edges = rect.edges();
    let corners = radii(
        shadow
            .radii
            .map(|radius| if radius > 0.0 { radius + spread } else { 0.0 }),
        rect,
    );
    // Raph Levien's approximation, as `canvas.wgsl` reads it. Its deviation is the Gaussian's
    // times √2, widened by a pixel's own, whose variance is 1/12, so that a blur thinner than a
    // pixel is drawn smooth; none for a sharp shadow, whose box is then drawn as a box is.
    let deviation = if sigma > 0.0 {
        (2.0 * sigma * sigma + 1.0 / 6.0).sqrt()
    } else {
        0.0
    };
    let (width, height) = (rect.width, rect.height);
    let shorter = width.min(height);
    let largest = shorter / 2.0;
    let mut radius = [0.0; 4];
    let mut exponent = [2.0; 4];
    for (corner, &corner_radius) in corners.iter().enumerate() {
        let r0 = corner_radius.hypot(1.15 * deviation).min(largest);
        radius[corner] = corner_radius.hypot(2.0 * deviation).min(largest);
        if r0 > 0.0 {
            exponent[corner] = 2.0 * radius[corner] / r0;
        }
    }
    // The longer side pulled in, the box made less long, as a blur makes it look.
    let (mut long_width, mut long_height) = (width, height);
    let mut scale = 1.0;
    if deviation > 0.0 {
        let fade = |side: f32| (-(0.5 * side / deviation).powi(2)).exp();
        let delta = 1.25 * deviation * (fade(width) - fade(height));
        long_width += delta.min(0.0);
        long_height -= delta.max(0.0);
        let mean_radius = corners.iter().sum::<f32>() / 4.0;
        scale = 0.5 * erf(0.5 * (long_width.max(long_height) - 0.5 * mean_radius) / deviation);
    }
    let center = [(edges[0] + edges[2]) / 2.0, (edges[1] + edges[3]) / 2.0];
    Some(Item {
        quad: outward([
            edges[0] - reach,
            edges[1] - reach,
            edges[2] + reach,
            edges[3] + reach,
        ]),
        shape: [
            center[0] - long_width / 2.0,
            center[1] - long_height / 2.0,
            center[0] + long_width / 2.0,
            center[1] + long_height / 2.0,
        ],
        radii: radius,
        color: straight(shadow.color),
        border: exponent,
        uv: exponent.map(|exponent| 1.0 / exponent),
        clip: clip(shadow.clip),
        widths: [
            shorter,
            scale,
            if deviation > 0.0 {
                1.0 / deviation
            } else {
                0.0
            },
            0.0,
        ],
        kind: [SHADOW, 0, 0, 0],
    })
}

/// The load of a pass that clears its target with `color`, encoded as the target mixes colors.
fn clear_with(color: LinearColor, encode: bool) -> wgpu::LoadOp<wgpu::Color> {
    let [r, g, b, a] = mixed(straight(color), encode).map(f64::from);
    wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a })
}

/// `edges` shrunk to whole pixels: those that they cover whole.
fn inward(edges: [f32; 4]) -> [f32; 4] {
    [
        edges[0].ceil(),
        edges[1].ceil(),
        edges[2].floor(),
        edges[3].floor(),
    ]
}

/// The edges that both `a` and `b` hold.
fn intersect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

/// The radii `corners` of the box of edges `edges`, made no larger than half its shorter side, then
/// rounded up to whole pixels, within the whole pixels of that half: the squares of its corners lie
/// on whole pixels, and hold its arcs.
fn whole_radii(corners: Radii, edges: [f32; 4]) -> [f32; 4] {
    let rect = PixelRect::from_edges(edges);
    let half = (rect.width.min(rect.height) / 2.0).floor();
    radii(corners, rect).map(|radius| radius.ceil().min(half))
}

/// The squares of the corners of the box of edges `edges` and radii `radii`, each its corner's
/// radius wide: top left, top right, bottom right, bottom left.
fn corner_squares(edges: [f32; 4], radii: [f32; 4]) -> [[f32; 4]; 4] {
    let [left, top, right, bottom] = edges;
    let [top_left, top_right, bottom_right, bottom_left] = radii;
    [
        [left, top, left + top_left, top + top_left],
        [right - top_right, top, right, top + top_right],
        [right - bottom_right, bottom - bottom_right, right, bottom],
        [left, bottom - bottom_left, left + bottom_left, bottom],
    ]
}

/// What of `bounds` lies outside the box of edges `hole` and radii `radii` or in its corners'
/// squares, as eight pieces that never overlap: the strips above and below it across `bounds`, those
/// beside it, and the squares of its corners. A piece that holds nothing is empty, its right or
/// bottom edge not beyond its left or top.
fn around(bounds: [f32; 4], hole: [f32; 4], radii: [f32; 4]) -> [[f32; 4]; 8] {
    let [left, top, right, bottom] = bounds;
    let [hole_left, hole_top, hole_right, hole_bottom] = intersect(hole, bounds);
    let [tl, tr, br, bl] = corner_squares([hole_left, hole_top, hole_right, hole_bottom], radii);
    [
        [left, top, right, hole_top],
        [left, hole_bottom, right, bottom],
        [left, hole_top, hole_left, hole_bottom],
        [hole_right, hole_top, right, hole_bottom],
        tl,
        tr,
        br,
        bl,
    ]
}

/// The error function, as `canvas.wgsl` computes it.
fn erf(x: f32) -> f32 {
    let y = x.clamp(-10.0, 10.0) * std::f32::consts::FRAC_2_SQRT_PI;
    let yy = y * y;
    let z = y + (0.24295 + (0.03395 + 0.0104 * yy) * yy) * (y * yy);
    z / (1.0 + z * z).sqrt()
}

/// What [`CanvasRenderer::draw`] drew, and what it cost.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CanvasStats {
    /// The items drawn.
    pub items: usize,
    /// The items left out, past what the renderer's store holds ([`CanvasRenderer::max_items`]).
    pub left_out: usize,
    /// The draws it took: one per run of items that read one image.
    pub draws: usize,
    /// The render passes it took: one, none for a canvas that draws nothing. Each boundary
    /// between passes costs the GPU a wait, which the interface's budget counts
    /// (`docs/adr/0245-the-interfaces-gpu-budget-counts-what-it-adds-to-the-frame.md`).
    pub passes: usize,
    /// How long a canvas took on the GPU: the latest that the renderer drew whose time came back, a
    /// few canvases ago, which is not this frame's total where it draws several; none where the
    /// device does not time passes (wgpu's `TIMESTAMP_QUERY`).
    pub gpu_time: Option<Duration>,
}

/// Where a renderer keeps a canvas's items for its shader to read, chosen when it is made from what
/// its device allows, not from its backend
/// (`docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md`). The items'
/// bytes, the draws and the CPU's work are the same with both: only the binding and the write
/// differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ItemStore {
    /// A storage buffer, which both stages of a pipeline read: on Vulkan, Direct3D 12 and Metal,
    /// and on GL where its vertex stage reads one.
    Buffer,
    /// A texture of `Rgba32Uint`, 2048 texels wide, a word of four 32-bit values a texel, floats
    /// as their bits: where a device cannot read a storage buffer in both stages, as WebGL2 and
    /// OpenGL ES 3.0, or one of OpenGL ES 3.1 that counts them in the fragment stage alone.
    Texture,
}

/// The store's GPU object, grown as canvases grow.
enum Store {
    /// The buffer, and its size in bytes.
    Buffer(Option<(wgpu::Buffer, u64)>),
    /// The texture and its view, and how many rows it may grow to: the device's largest texture.
    Texture(Option<(wgpu::Texture, wgpu::TextureView)>, u32),
}

/// What draws canvases into targets of one format: its pipeline, made from [`SHADER`] or from
/// the source that [`CanvasRenderer::set_shader`] gives, its layouts, its store, grown as canvases
/// grow, its sampler, an image for the items that read none, and its timer.
///
/// It holds wgpu objects of the device it was made with, and none of the device itself: after a
/// lost device, it is dropped before the device is replaced, and one made with the new device draws
/// again. On a lost device, it draws nothing and reports nothing: wgpu cannot be asked whether its
/// device is lost, and its host reports the loss.
pub struct CanvasRenderer {
    frame_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: wgpu::RenderPipeline,
    /// The same shader, its items replacing what lies under them: a window's margins; made at the
    /// first canvas that draws a window, so that a program that draws none pays nothing for it.
    replacing: Option<wgpu::RenderPipeline>,
    /// The WGSL of the shader that the pipelines are made from: [`SHADER`], or the one that
    /// [`CanvasRenderer::set_shader`] gave.
    source: String,
    format: wgpu::TextureFormat,
    frame: wgpu::Buffer,
    /// The items, then the transforms that they name.
    store: Store,
    /// The most items that the store holds.
    max_items: usize,
    sampler: wgpu::Sampler,
    blank: wgpu::TextureView,
    /// Behind a lock, so that the canvas's renderer is shared between threads: a timer receives its
    /// times through a channel.
    timer: Option<Mutex<Timer>>,
    warned_of_items: bool,
}

impl CanvasRenderer {
    /// What draws canvases into targets of `format`, with `device`, its embedded shader,
    /// [`SHADER`], compiled; `queue` writes its first values. Its passes are timed where the device
    /// has wgpu's `TIMESTAMP_QUERY`. It keeps its items in a storage buffer where the device's
    /// limits allow one and the device accepts it in the vertex stage, a layout tried in an error
    /// scope of its own; in a texture otherwise ([`ItemStore`]).
    ///
    /// `format` is one that the canvas draws into: `Rgba8Unorm` or `Bgra8Unorm`, into which it
    /// writes colors already encoded as sRGB; their sRGB forms, which it draws into through a view
    /// without the encoding, which the device must allow (not on OpenGL ES nor WebGL2); or
    /// `Rgba16Float`, linear.
    ///
    /// # Errors
    ///
    /// [`Error::OutOfMemory`] if the GPU cannot hold its buffers, textures or queries,
    /// [`Error::Shader`] or [`Error::Pipeline`] if the device refuses its shader or its pipeline,
    /// as Direct3D 12's shader compiler may.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self, Error> {
        let (frame_layout, item_store) = frame_layout(device);
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("canvas image"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("canvas"),
            bind_group_layouts: &[Some(&frame_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let pipeline = pipeline(device, &pipeline_layout, format, item_store, SHADER, false)?;
        let (frame, blank, timer) = within_memory(device, "canvas", || {
            let frame = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("canvas"),
                size: FRAME_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let blank = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("canvas blank"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let timer = device
                .features()
                .contains(wgpu::Features::TIMESTAMP_QUERY)
                .then(|| Timer::new(device, queue));
            (frame, blank, timer)
        })?;
        queue.write_texture(
            blank.as_image_copy(),
            &[255; 4],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("canvas"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        let (store, max_items) = match item_store {
            ItemStore::Buffer => (Store::Buffer(None), MAX_CANVAS_ITEMS),
            ItemStore::Texture => {
                let rows = device.limits().max_texture_dimension_2d;
                let words = u64::from(STORE_ROW) * u64::from(rows);
                let items = (words - TRANSFORMS_SIZE / WORD_SIZE) / (ITEM_SIZE / WORD_SIZE);
                let items = usize::try_from(items).unwrap_or(usize::MAX);
                (Store::Texture(None, rows), items.min(MAX_CANVAS_ITEMS))
            }
        };
        Ok(Self {
            frame_layout,
            image_layout,
            pipeline_layout,
            pipeline,
            replacing: None,
            source: SHADER.to_owned(),
            format,
            frame,
            store,
            max_items,
            sampler,
            blank: blank.create_view(&wgpu::TextureViewDescriptor::default()),
            timer: timer.map(Mutex::new),
            warned_of_items: false,
        })
    }

    /// Makes the pipeline again from `source`, the WGSL of a shader that replaces [`SHADER`], as a
    /// program that reloads its shaders while it runs asks, with `device`, the renderer's. A source
    /// that does not compile, or whose pipeline is refused, leaves the pipeline as it was: the
    /// canvas draws on with it. Its errors are caught in scopes of its own: they never reach the
    /// device's handler, nor a scope of its host. As for [`SHADER`], the renderer appends to it the
    /// function that reads its store, `word`, and the store's binding, `@group(0) @binding(1)`,
    /// which `source` must not declare.
    ///
    /// # Errors
    ///
    /// [`Error::Shader`] if the shader does not compile, labelled `canvas.wgsl`, with the line and
    /// column of the error; [`Error::Pipeline`] if its pipeline is refused.
    pub fn set_shader(&mut self, device: &wgpu::Device, source: &str) -> Result<(), Error> {
        self.pipeline = pipeline(
            device,
            &self.pipeline_layout,
            self.format,
            self.item_store(),
            source,
            false,
        )?;
        source.clone_into(&mut self.source);
        // Made again from the new source at the next canvas that draws a window.
        self.replacing = None;
        Ok(())
    }

    /// Where it keeps a canvas's items, as its device allows.
    pub fn item_store(&self) -> ItemStore {
        match self.store {
            Store::Buffer(_) => ItemStore::Buffer,
            Store::Texture(..) => ItemStore::Texture,
        }
    }

    /// The most items that one canvas draws with it: [`MAX_CANVAS_ITEMS`] from a storage buffer;
    /// from a texture, those that the device's largest texture holds, 466,033 in 2048 rows, at
    /// most [`MAX_CANVAS_ITEMS`].
    pub fn max_items(&self) -> usize {
        self.max_items
    }

    /// Records `canvas`, drawn over what `target` holds, into `context`'s encoder, in a pass of its
    /// own: after a frame's views, the interface over them (`docs/adr/0137-the-canvas.md`). A
    /// canvas that draws a window clears the target first, what views drew there included: a host
    /// draws no view into a window's image whose interface draws the window.
    /// `images` are the images that its quads name by their index ([`ImageId`]), each a view of a
    /// texture of the device: of one channel, `R8Unorm`, how much of each texel a shape covers,
    /// drawn in a color ([`ImageKind::Coverage`]); of colors, drawn as they are
    /// ([`ImageKind::Color`]), not multiplied by their alpha, decoded first if the view is sRGB.
    /// Texels are filtered before they are multiplied by their alpha: a transparent texel beside an
    /// opaque one lends it its color, so that a transparent texel should hold its neighbours'
    /// colors, or the edge between them darkens. A view drawn by an earlier pass, as an editor's
    /// viewport, is drawn so too.
    ///
    /// The target is any texture of the renderer's format: a window's image, or one that a panel
    /// shows. Into a target of an sRGB format, the canvas's colors mix as their sRGB values do, as
    /// design tools mix them: it draws through a view of the target without the encoding, its colors
    /// encoded first, which the target must allow, its format without sRGB among its view formats
    /// (`docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md`); into
    /// `Rgba8Unorm` or `Bgra8Unorm`, they are written encoded the same way; into `Rgba16Float`,
    /// they mix linearly. The view is made at each draw, and
    /// kept by none.
    ///
    /// The queue writes the items before the host submits the encoder, which it does before this
    /// renderer draws again ([`DrawContext`]). Returns what it drew and the GPU time of an earlier
    /// canvas, the latest that came back once its encoder was submitted and the GPU finished it,
    /// which wgpu sees at a later submission.
    ///
    /// # Errors
    ///
    /// [`Error::OutOfMemory`] if the GPU cannot hold the canvas's items: nothing is recorded then.
    /// [`Error::Shader`] or [`Error::Pipeline`] if the device refuses the pipeline whose items
    /// replace what the target holds, made at the first canvas that draws a window: nothing is
    /// recorded then either.
    ///
    /// # Panics
    ///
    /// If `target` does not have the renderer's format, or holds several samples per pixel. If an
    /// item drawn reads an [`ImageId`] that is not below `images.len()`. wgpu refuses, through the
    /// device's handler or its host's scopes, a target that does not allow its view without sRGB,
    /// an object of another device, and a canvas that draws its own target as an image.
    pub fn draw(
        &mut self,
        context: &mut DrawContext<'_>,
        canvas: &Canvas,
        images: &[&wgpu::TextureView],
        target: &wgpu::Texture,
    ) -> Result<CanvasStats, Error> {
        assert!(
            target.format() == self.format,
            "the renderer draws canvases into {:?} targets, not into one of {:?}",
            self.format,
            target.format()
        );
        assert!(
            target.sample_count() == 1,
            "a canvas draws into targets of one sample per pixel, not of {}",
            target.sample_count()
        );
        let count = canvas.items.len().min(self.max_items);
        let left_out = canvas.items.len() - count;
        let batches = canvas.batches(count);
        // The image of a run is the image of each of its items that reads one.
        if let Some(ImageId(missing)) = batches
            .iter()
            .filter_map(|&(_, image)| image)
            .find(|image| image.0 as usize >= images.len())
        {
            panic!(
                "an item of the canvas reads image {missing}, beyond the images given ({})",
                images.len()
            );
        }
        if left_out > 0 && !self.warned_of_items {
            tracing::warn!(
                left_out,
                "a canvas draws more than {} items: the last ones are left out (said once per \
                 renderer)",
                self.max_items
            );
            self.warned_of_items = true;
        }
        let mut timer = self
            .timer
            .as_ref()
            .map(|timer| timer.lock().unwrap_or_else(PoisonError::into_inner));
        let gpu_time = timer.as_mut().and_then(|timer| timer.latest());
        if count == 0 {
            // A window's clear alone, which a program that draws nothing in it still shows.
            let passes = match canvas.clear {
                Some(color) => {
                    let view = target.create_view(&wgpu::TextureViewDescriptor {
                        label: Some("canvas target"),
                        format: Some(self.format.remove_srgb_suffix()),
                        ..wgpu::TextureViewDescriptor::default()
                    });
                    let _ = context
                        .encoder
                        .begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("canvas"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: clear_with(color, encodes(self.format)),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..wgpu::RenderPassDescriptor::default()
                        });
                    1
                }
                None => 0,
            };
            return Ok(CanvasStats {
                left_out,
                gpu_time,
                passes,
                ..CanvasStats::default()
            });
        }
        let device = context.device;
        if canvas.replacing > 0 && self.replacing.is_none() {
            self.replacing = Some(pipeline(
                device,
                &self.pipeline_layout,
                self.format,
                self.item_store(),
                &self.source,
                true,
            )?);
        }
        let encode = encodes(self.format);
        let written = store_bytes(&canvas.items[..count], encode);
        if !self.store.write(context, &written)? {
            return Ok(CanvasStats {
                left_out,
                gpu_time,
                ..CanvasStats::default()
            });
        };
        let mut frame = Vec::new();
        push_f32s(
            &mut frame,
            &[
                target.width() as f32,
                target.height() as f32,
                if encode { 1.0 } else { 0.0 },
            ],
        );
        let transforms =
            u32::try_from(count as u64 * ITEM_SIZE / WORD_SIZE).expect("within MAX_CANVAS_ITEMS");
        frame.extend_from_slice(&transforms.to_le_bytes());
        let (window, window_radii) = canvas.window.unwrap_or(([0.0; 4], [0.0; 4]));
        push_f32s(&mut frame, &window);
        push_f32s(&mut frame, &window_radii);
        context.queue.write_buffer(&self.frame, 0, &frame);
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("canvas"),
            layout: &self.frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: match &self.store {
                        Store::Buffer(Some((buffer, _))) => buffer.as_entire_binding(),
                        Store::Texture(Some((_, view)), _) => {
                            wgpu::BindingResource::TextureView(view)
                        }
                        _ => unreachable!("written above"),
                    },
                },
            ],
        });
        let groups: Vec<wgpu::BindGroup> = batches
            .iter()
            .map(|&(_, image)| {
                let view = image.map_or(&self.blank, |id| images[id.0 as usize]);
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("canvas image"),
                    layout: &self.image_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                })
            })
            .collect();
        // An sRGB target is drawn into without its encoding, the shader encoding the colors, so
        // that they mix as sRGB values.
        let view = target.create_view(&wgpu::TextureViewDescriptor {
            label: Some("canvas target"),
            format: Some(self.format.remove_srgb_suffix()),
            ..wgpu::TextureViewDescriptor::default()
        });
        let timed = timer.as_mut().and_then(|timer| timer.take_slot());
        {
            let mut pass = context
                .encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("canvas"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: canvas
                                .clear
                                .map_or(wgpu::LoadOp::Load, |color| clear_with(color, encode)),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: timed.as_ref().map(TimedSlot::timestamp_writes),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            pass.set_bind_group(0, &frame_group, &[]);
            for ((range, _), group) in batches.iter().zip(&groups) {
                pass.set_pipeline(match &self.replacing {
                    Some(replacing) if range.start < canvas.replacing => replacing,
                    _ => &self.pipeline,
                });
                pass.set_bind_group(1, group, &[]);
                let first = u32::try_from(range.start * 6).expect("within MAX_CANVAS_ITEMS");
                let last = u32::try_from(range.end * 6).expect("within MAX_CANVAS_ITEMS");
                pass.draw(first..last, 0..1);
            }
        }
        if let Some(timed) = timed {
            timed.read_back(context.encoder);
        }
        Ok(CanvasStats {
            items: count,
            left_out,
            draws: batches.len(),
            passes: 1,
            gpu_time,
        })
    }
}

impl Store {
    /// Writes `bytes`, the items and the transforms, into the store, grown to hold them; `false`
    /// on a lost device, where a store made after the loss is invalid, and nothing is to be drawn.
    ///
    /// A store made anew is filled through a buffer's mapping, which a buffer made on a lost
    /// device refuses without a word, where the queue would refuse to write it with an error that
    /// no loss excuses; a texture is then copied from that buffer in the encoder. The queue writes
    /// a store made before.
    fn write(&mut self, context: &mut DrawContext<'_>, bytes: &[u8]) -> Result<bool, Error> {
        let device = context.device;
        let length = bytes.len() as u64;
        match self {
            Store::Buffer(buffer) => {
                let size = length.next_power_of_two().max(ITEM_SIZE * 64);
                if buffer.as_ref().is_none_or(|&(_, held)| held < size) {
                    let grown = within_memory(device, "canvas items", || {
                        device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("canvas items"),
                            size,
                            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                            mapped_at_creation: true,
                        })
                    })?;
                    let Ok(mut mapped) = grown.get_mapped_range_mut(..) else {
                        return Ok(false);
                    };
                    mapped.slice(..bytes.len()).copy_from_slice(bytes);
                    drop(mapped);
                    grown.unmap();
                    *buffer = Some((grown, size));
                } else {
                    let (held, _) = buffer.as_ref().expect("checked above");
                    context.queue.write_buffer(held, 0, bytes);
                }
                Ok(true)
            }
            Store::Texture(texture, max_rows) => {
                let used = rows(bytes.len()).map(|part| part.y + part.height).max();
                let height = used.unwrap_or(1).next_power_of_two().min(*max_rows);
                if let Some((held, _)) = texture.as_ref()
                    && held.height() >= height
                {
                    for part in rows(bytes.len()) {
                        context.queue.write_texture(
                            part.texel_copy(held),
                            &bytes[part.bytes.clone()],
                            part.layout(0),
                            part.extent(),
                        );
                    }
                    return Ok(true);
                }
                let (grown, staging) = within_memory(device, "canvas items", || {
                    let grown = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("canvas items"),
                        size: wgpu::Extent3d {
                            width: STORE_ROW,
                            height,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba32Uint,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                    });
                    let staging = device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("canvas items staging"),
                        size: length,
                        usage: wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: true,
                    });
                    (grown, staging)
                })?;
                // A texture made anew is filled through a buffer's mapping, as a buffer is, which a
                // device lost refuses without a word, then copied in the encoder.
                let Ok(mut mapped) = staging.get_mapped_range_mut(..) else {
                    return Ok(false);
                };
                mapped.copy_from_slice(bytes);
                drop(mapped);
                staging.unmap();
                for part in rows(bytes.len()) {
                    context.encoder.copy_buffer_to_texture(
                        wgpu::TexelCopyBufferInfo {
                            buffer: &staging,
                            layout: part.layout(part.bytes.start as u64),
                        },
                        part.texel_copy(&grown),
                        part.extent(),
                    );
                }
                let view = grown.create_view(&wgpu::TextureViewDescriptor::default());
                *texture = Some((grown, view));
                Ok(true)
            }
        }
    }
}

/// A part of the store's texture that one copy writes: rows of `STORE_ROW` texels, or the start
/// of one row.
struct Rows {
    /// The part's bytes in the store's.
    bytes: std::ops::Range<usize>,
    /// Its first row.
    y: u32,
    /// Its width and height, in texels.
    width: u32,
    height: u32,
}

/// The parts of the store's texture that `length` bytes fill: their full rows in one copy, then
/// the last row's start in another, so that no padding is written. Each row of 32 KiB keeps the
/// alignment that a copy from a buffer asks.
fn rows(length: usize) -> impl Iterator<Item = Rows> {
    let row = STORE_ROW as usize * WORD_SIZE as usize;
    let full = length / row;
    let rest = (length % row) / WORD_SIZE as usize;
    [
        Rows {
            bytes: 0..full * row,
            y: 0,
            width: STORE_ROW,
            height: full as u32,
        },
        Rows {
            bytes: full * row..length,
            y: full as u32,
            width: rest as u32,
            height: 1,
        },
    ]
    .into_iter()
    .filter(|part| !part.bytes.is_empty())
}

impl Rows {
    fn texel_copy<'t>(&self, texture: &'t wgpu::Texture) -> wgpu::TexelCopyTextureInfo<'t> {
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: 0,
                y: self.y,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        }
    }

    /// The layout of its bytes, from `offset`: a row's length given for several rows alone, whose
    /// 32 KiB keep the alignment that a copy from a buffer asks; a single row needs none.
    fn layout(&self, offset: u64) -> wgpu::TexelCopyBufferLayout {
        wgpu::TexelCopyBufferLayout {
            offset,
            bytes_per_row: (self.height > 1).then_some(STORE_ROW * WORD_SIZE as u32),
            rows_per_image: None,
        }
    }

    fn extent(&self) -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        }
    }
}

/// The layout of the frame's values and of the store, and the store it reads: a storage buffer
/// where the device's limits allow one and the device accepts it in the vertex stage, which a
/// device of OpenGL ES may refuse, its limits counting the fragment stage's alone; a texture
/// otherwise. The device has no downlevel flags to ask: the buffer's layout is tried in a scope of
/// its own, and refused, a texture's is made instead.
fn frame_layout(device: &wgpu::Device) -> (wgpu::BindGroupLayout, ItemStore) {
    let layout = |store: wgpu::BindGroupLayoutEntry| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("canvas"),
            entries: &[
                buffer_entry(0, wgpu::BufferBindingType::Uniform, FRAME_SIZE),
                store,
            ],
        })
    };
    if device.limits().max_storage_buffers_per_shader_stage >= 1 {
        let (buffer, refused) = within_checks(device, || {
            layout(buffer_entry(
                1,
                wgpu::BufferBindingType::Storage { read_only: true },
                ITEM_SIZE,
            ))
        });
        if refused.is_none() {
            return (buffer, ItemStore::Buffer);
        }
    }
    let texture = layout(wgpu::BindGroupLayoutEntry {
        binding: 1,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    });
    (texture, ItemStore::Texture)
}

/// A uniform or storage buffer of `size` bytes at least, at `binding`, which both stages read.
fn buffer_entry(
    binding: u32,
    ty: wgpu::BufferBindingType,
    size: u64,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: NonZeroU64::new(size),
        },
        count: None,
    }
}

/// A pipeline of the canvas, from the WGSL `source` and the reader of `store` appended to it, for
/// targets of `format`, which it draws into without their sRGB encoding if they have one: its items
/// lie over the target, or replace what it holds where `replacing`; the shader and the pipeline
/// checked in scopes of their own.
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    store: ItemStore,
    source: &str,
    replacing: bool,
) -> Result<wgpu::RenderPipeline, Error> {
    let reader = match store {
        ItemStore::Buffer => READ_BUFFER,
        ItemStore::Texture => READ_TEXTURE,
    };
    let (module, error) = within_checks(device, || {
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(SHADER_LABEL),
            source: wgpu::ShaderSource::Wgsl(format!("{source}\n{reader}").into()),
        })
    });
    if let Some(error) = error {
        return Err(Error::Shader {
            label: SHADER_LABEL.to_owned(),
            message: error.to_string().trim_end().to_owned(),
        });
    }
    let (label, blend) = if replacing {
        ("canvas replacing", None)
    } else {
        (
            "canvas",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        )
    };
    let (pipeline, error) = within_checks(device, || {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: format.remove_srgb_suffix(),
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    });
    match error {
        None => Ok(pipeline),
        Some(error) => Err(Error::Pipeline {
            label: label.to_owned(),
            message: error.to_string().trim_end().to_owned(),
        }),
    }
}

/// How many canvases can wait for their times: while that many do, the next ones go untimed.
const TIMER_SLOTS: usize = 4;

/// Times the canvas's passes: a timestamp written when a pass starts and ends, read back once the
/// GPU has finished it, so that nothing waits for the GPU. It never polls the device, on which
/// wgpu panics when the poll finds a lost Vulkan device: wgpu maps a readback once the encoder that
/// fills it is submitted ([`wgpu::CommandEncoder::map_buffer_on_submit`]), and gives it at a later
/// submission that finds the work done. A canvas whose encoder is dropped unsubmitted gives its
/// slot back untimed.
struct Timer {
    queries: wgpu::QuerySet,
    slots: Vec<Slot>,
    /// The slots whose readback came back, sent by wgpu's callbacks: mapped, or not.
    mapped: mpsc::Receiver<(usize, bool)>,
    sender: mpsc::Sender<(usize, bool)>,
    /// Nanoseconds per timestamp tick.
    period: f32,
    /// The time of the latest canvas whose time came back.
    latest: Option<Duration>,
}

/// The buffers of one timed canvas.
struct Slot {
    /// Where its two timestamps are resolved.
    resolve: wgpu::Buffer,
    /// Where they are copied for the CPU to read.
    readback: wgpu::Buffer,
    /// Whether a canvas has taken it and its time has not come back yet.
    in_flight: bool,
}

/// A slot taken by the canvas being recorded.
struct TimedSlot<'t> {
    timer: &'t Timer,
    index: usize,
}

impl Timer {
    /// A timer of the canvas's passes, created inside its caller's scope of memory.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("canvas"),
            ty: wgpu::QueryType::Timestamp,
            count: 2 * TIMER_SLOTS as u32,
        });
        let size = u64::from(2 * wgpu::QUERY_SIZE);
        let slots = (0..TIMER_SLOTS)
            .map(|_| Slot {
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("canvas timestamps"),
                    size,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                readback: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("canvas timestamps readback"),
                    size,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                in_flight: false,
            })
            .collect();
        let (sender, mapped) = mpsc::channel();
        Self {
            queries,
            slots,
            mapped,
            sender,
            period: queue.get_timestamp_period(),
            latest: None,
        }
    }

    /// The time of the latest canvas whose time came back, the slots that came back freed. Reading
    /// takes no time worth measuring and never waits for the GPU.
    fn latest(&mut self) -> Option<Duration> {
        while let Ok((index, mapped)) = self.mapped.try_recv() {
            let slot = &mut self.slots[index];
            if !mapped {
                slot.in_flight = false;
                continue;
            }
            match slot.readback.get_mapped_range(..) {
                Ok(bytes) => {
                    let timestamp = |at: usize| {
                        let bytes: [u8; 8] = bytes[at..at + 8].try_into().unwrap_or([0; 8]);
                        u64::from_le_bytes(bytes)
                    };
                    let ticks = timestamp(8).saturating_sub(timestamp(0));
                    let nanoseconds = ticks as f64 * f64::from(self.period);
                    self.latest = Some(Duration::from_nanos(nanoseconds as u64));
                }
                // wgpu maps a readback whose device was lost while its work ran, then refuses
                // it: destroyed, it is neither read, unmapped nor used again.
                Err(_) => {
                    tracing::debug!("a canvas's time could not be read back");
                    continue;
                }
            }
            slot.readback.unmap();
            slot.in_flight = false;
        }
        self.latest
    }

    /// A slot for the canvas being recorded, `None` while every slot waits for its time.
    fn take_slot(&mut self) -> Option<TimedSlot<'_>> {
        let index = self.slots.iter().position(|slot| !slot.in_flight)?;
        self.slots[index].in_flight = true;
        Some(TimedSlot { timer: self, index })
    }
}

impl TimedSlot<'_> {
    /// The timestamps that the canvas's pass writes, at its start and its end.
    fn timestamp_writes(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        let first = 2 * self.index as u32;
        wgpu::RenderPassTimestampWrites {
            query_set: &self.timer.queries,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        }
    }

    /// Records, after the pass, the copy of its timestamps into the slot's readback, mapped once
    /// `encoder` is submitted and the GPU has finished it.
    fn read_back(self, encoder: &mut wgpu::CommandEncoder) {
        let slot = &self.timer.slots[self.index];
        let first = 2 * self.index as u32;
        encoder.resolve_query_set(&self.timer.queries, first..first + 2, &slot.resolve, 0);
        encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.readback, 0, None);
        let mut returned = Returned {
            sender: self.timer.sender.clone(),
            index: self.index,
        };
        encoder.map_buffer_on_submit(&slot.readback, wgpu::MapMode::Read, .., move |result| {
            returned.send(result.is_ok());
        });
    }
}

/// What gives a timed slot back to its timer: wgpu's callback once the readback is mapped, or its
/// drop, when the encoder is dropped without being submitted, which drops the callback uncalled.
struct Returned {
    sender: mpsc::Sender<(usize, bool)>,
    index: usize,
}

impl Returned {
    /// Gives the slot back, its readback mapped or not.
    fn send(&mut self, mapped: bool) {
        // The renderer may be gone by then: a slot that nobody reads is no loss.
        let _ = self.sender.send((self.index, mapped));
        // Sent once: the drop that follows sends nothing.
        self.index = usize::MAX;
    }
}

impl Drop for Returned {
    fn drop(&mut self) {
        if self.index != usize::MAX {
            let _ = self.sender.send((self.index, false));
        }
    }
}

/// Whether the canvas encodes its colors as sRGB before they mix, into a target of `format`: one
/// of sRGB, which it draws into without the encoding, or of 8 bits a channel without one, which
/// holds colors encoded
/// (`docs/adr/0243-the-canvas-reads-its-items-by-index-from-a-buffer-or-a-texture.md`).
fn encodes(format: wgpu::TextureFormat) -> bool {
    format.is_srgb()
        || matches!(
            format,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm
        )
}

/// The store's bytes, as the shader reads them, little-endian: `items`, their colors mixed as the
/// target mixes them ([`mixed`]), sRGB-encoded if `encode`, then the transforms.
fn store_bytes(items: &[Item], encode: bool) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(items.len() * ITEM_SIZE as usize + TRANSFORMS_SIZE as usize);
    // Items in a row often share their colors, as the glyphs of a text do: each is mixed once.
    let mut last = [([f32::NAN; 4], [0.0; 4]); 2];
    let mut mix = |color: [f32; 4], slot: usize| {
        if color != last[slot].0 {
            last[slot] = (color, mixed(color, encode));
        }
        last[slot].1
    };
    for item in items {
        let gradient = item.kind[0] == GRADIENT;
        let border = match item.kind[0] {
            BOX => mix(item.border, 1),
            GRADIENT => mixed(item.border, encode),
            _ => item.border,
        };
        // A gradient's corners are colors, mixed as the target mixes them.
        let (uv, widths) = if gradient {
            (mixed(item.uv, encode), mixed(item.widths, encode))
        } else {
            (item.uv, item.widths)
        };
        // The item's bytes laid out in place, then appended at once: as fast however the
        // compiler inlines a vector's growth.
        let mut laid_out = [0; ITEM_SIZE as usize];
        let floats = [
            item.quad,
            item.shape,
            item.radii,
            mix(item.color, 0),
            border,
            uv,
            item.clip,
            widths,
        ];
        let (words, kind) = laid_out.as_chunks_mut::<4>().0.split_at_mut(32);
        for (word, value) in words.iter_mut().zip(floats.as_flattened()) {
            *word = value.to_le_bytes();
        }
        for (word, value) in kind.iter_mut().zip(item.kind) {
            *word = value.to_le_bytes();
        }
        bytes.extend_from_slice(&laid_out);
    }
    push_f32s(&mut bytes, TRANSFORMS.as_flattened());
    bytes
}

/// Appends `values` as little-endian 32-bit floats.
fn push_f32s(bytes: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of the store's texture that `items` and the transforms fill: (first word, first
    /// row, width, height) of each.
    fn parts(items: usize) -> Vec<(usize, u32, u32, u32)> {
        let length = items * ITEM_SIZE as usize + TRANSFORMS_SIZE as usize;
        rows(length)
            .map(|part| {
                (
                    part.bytes.start / WORD_SIZE as usize,
                    part.y,
                    part.width,
                    part.height,
                )
            })
            .collect()
    }

    #[test]
    fn the_store_s_bytes_fill_whole_rows_then_the_start_of_one() {
        // 9 words an item and 2 of transforms: 227 items within a row's 2048 words.
        assert_eq!(parts(0), [(0, 0, 2, 1)]);
        assert_eq!(parts(227), [(0, 0, 2045, 1)]);
        // A row whole, then the start of the next.
        assert_eq!(parts(300), [(0, 0, 2048, 1), (2048, 1, 654, 1)]);
        // Rows whole and nothing more: 910 items and the transforms are 8192 words.
        assert_eq!(parts(910), [(0, 0, 2048, 4)]);
        assert_eq!(parts(911), [(0, 0, 2048, 4), (8192, 4, 9, 1)]);
    }
}
