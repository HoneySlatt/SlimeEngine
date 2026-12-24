//! The host's own device and its windows' surfaces, which uwui-render draws each frame into
//! (`docs/adr/0244-the-engine-lends-its-device-through-a-guarded-door.md`).
//!
//! The device is opened with wgpu's hint `MemoryHints::MemoryUsage`, whose allocator reserves
//! small blocks of video memory rather than the large ones of `Performance`, wgpu's default: an
//! application's interface never fills them. It asks for no optional feature: nothing reads the
//! GPU's times of its passes. The adapter is the one that uses the least power, an integrated GPU
//! where there is one, unless `WGPU_POWER_PREF` names another.
//!
//! One device draws every window, each window a surface of its own ([`Surface`]): the device holds
//! no window's handles, which each surface keeps
//! (`docs/adr/0324-several-windows-the-run-ends-with-the-last-a-signal-asked-once-targets-removed-m6d7e-cut-in-three.md`).
//! A lost device is replaced by a new one, every surface made again on it ([`Device::restore`]),
//! and a lost surface made again ([`Surface::make_again`]); the host decides when, within its
//! budget (`crate::recovery`). A surface's alpha is part of its configuration: premultiplied while
//! its window shows what lies behind it, in a frame's margins or rounded corners, where the surface
//! offers it; opaque otherwise; kept as the surface or the device is made again
//! (`docs/adr/0328-the-frames-shape-decided-by-uwui-four-rounded-corners-a-solid-frame-m6d7e2b-cut-in-two.md`).
//! Nothing of the interface lives on the device but what `uwui-render`
//! makes again at its first frame: the atlas of glyphs and the canvas's buffers. The program gives
//! no image yet; once it does, the host makes them again from their source
//! (`docs/adr/0305-uwuis-desktop-host-makes-its-device-and-surface-again-a-programs-images-made-again-from-their-source.md`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use uwui::display::DisplayList;
use uwui::text::Fonts;
use uwui::time::Instant;
use uwui_render::{DrawContext, UiRenderer};

use crate::statistics::{Reading, Statistics, Told};

/// Why the device or the surface failed.
#[derive(Debug)]
pub(crate) struct GpuError(String);

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuError {}

fn error(what: &str, cause: impl std::fmt::Display) -> GpuError {
    GpuError(format!("{what}: {cause}"))
}

/// How many times in a row the surface is lost and made again without an image between before it
/// is given up: a surface lost at every frame is otherwise made again, with a warning, at every
/// frame (`docs/adr/0025-giving-up-a-lost-surface.md`).
const MAX_LOSSES_IN_A_ROW: u32 = 3;

/// What the window's surface gives a frame to draw into.
#[derive(Debug)]
pub(crate) enum Acquired {
    /// An image.
    Image(wgpu::SurfaceTexture),
    /// None now: it is late, tried again later.
    Late,
    /// None while no part of the window shows, as AppKit tells on macOS: the platform's signal comes
    /// once the window shows again.
    Hidden,
}

/// What keeps a window from having an image now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    /// The device is lost: the host replaces it ([`Device::restore`]).
    Device,
    /// The window's surface is given up: the host makes it again after a wait
    /// ([`Surface::make_again`]).
    Surface,
}

/// A window's swap chain, the texture of the last image taken from it, and what tells when its
/// images showed.
///
/// wgpu 30 keeps an image taken when the device refused to present or discard it, lost before the
/// host knew, and on Vulkan its discard does nothing: the image stays taken from the swap chain,
/// with its synchronization. wgpu panics when it destroys a swap chain whose synchronization an
/// image holds. Destroying the image's texture releases it, and does nothing to an image presented;
/// so the last one is destroyed before the surface is configured again, made again or dropped, as
/// the engine's `Surface::release_image` does (`crates/slime-gfx/src/surface.rs`,
/// `docs/adr/0103-a-lost-device-is-recovered-wherever-the-loss-is-found.md`).
struct SwapChain {
    surface: wgpu::Surface<'static>,
    image: Option<wgpu::Texture>,
    /// Of this swap chain alone: DXGI numbers each one's presents anew.
    statistics: Statistics,
}

/// DXGI told no statistics: its refreshes' counts may start anew.
struct Disjoint;

impl SwapChain {
    fn new(surface: wgpu::Surface<'static>) -> Self {
        Self {
            surface,
            image: None,
            statistics: Statistics::default(),
        }
    }

    /// The number that DXGI gave the last present; none where the surface is not Direct3D 12's.
    ///
    /// Its types, as [`reading`](Self::reading)'s, are the `windows` crate's, which wgpu-hal shows:
    /// used in these two functions alone, never named, so that no dependency of the host's own must
    /// follow wgpu's version of it (ADR-0341).
    #[cfg(windows)]
    fn last_present(&self) -> Option<u32> {
        #[expect(unsafe_code, reason = "wgpu's own swap chain, asked for a number")]
        // SAFETY: `swap_chain` gives a counted reference, which keeps wgpu's swap chain alive for the
        // call; the call reads it alone, and nothing here destroys or changes what wgpu owns.
        let number = unsafe {
            let chain = self
                .surface
                .as_hal::<wgpu::hal::api::Dx12>()?
                .swap_chain()?;
            chain.GetLastPresentCount()
        };
        number.ok()
    }

    /// What DXGI's statistics tell now, an error where they tell nothing, as at the first reading
    /// and at a change of the display's mode; none where the surface is not Direct3D 12's.
    #[cfg(windows)]
    fn reading(&self) -> Option<Result<Reading, Disjoint>> {
        #[expect(unsafe_code, reason = "wgpu's own swap chain, asked what it showed")]
        // SAFETY: as in `last_present`; the pointer is to a live value of the type that the call
        // fills.
        let (read, told) = unsafe {
            let chain = self
                .surface
                .as_hal::<wgpu::hal::api::Dx12>()?
                .swap_chain()?;
            let mut told = Default::default();
            (chain.GetFrameStatistics(&raw mut told), told)
        };
        Some(read.map_err(|_| Disjoint).map(|()| Reading {
            present: told.PresentCount,
            refresh: told.PresentRefreshCount,
            timed: (
                told.SyncRefreshCount,
                uwui_windowing::performance_count(u64::try_from(told.SyncQPCTime).unwrap_or(0)),
            ),
        }))
    }

    #[cfg(not(windows))]
    #[expect(clippy::unused_self, reason = "Windows' reads its surface")]
    fn last_present(&self) -> Option<u32> {
        None
    }

    #[cfg(not(windows))]
    #[expect(clippy::unused_self, reason = "Windows' reads its surface")]
    fn reading(&self) -> Option<Result<Reading, Disjoint>> {
        None
    }

    /// Lets the swap chain go, or be configured again, with the last image taken.
    fn release_image(&mut self) {
        if let Some(image) = self.image.take() {
            image.destroy();
        }
    }
}

impl Drop for SwapChain {
    fn drop(&mut self) {
        self.release_image();
    }
}

/// The device, its queue and the renderer that draws every window.
pub(crate) struct Device {
    renderer: UiRenderer,
    queue: wgpu::Queue,
    device: wgpu::Device,
    adapter: wgpu::Adapter,
    /// The instance that made the device, which makes the surfaces and the device's replacement.
    instance: wgpu::Instance,
    /// The images' format, which the renderer draws in: every window's surface takes it.
    format: wgpu::TextureFormat,
    /// Whether the adapter draws on the processor: a lost device of a GPU is never replaced by one
    /// on the processor, which would draw each frame many times slower.
    software: bool,
    /// Set when the device is lost, by its callback or on purpose.
    lost: Arc<AtomicBool>,
    /// Whether the next draw loses the device before its submission: the door of the tests.
    lose_at_draw: bool,
    /// The adapter, its driver and its API, as a crash report tells them.
    described: String,
}

/// A window's surface on the device: its swap chain, its configuration, and its window's raw
/// handles, on which it is made again.
pub(crate) struct Surface {
    swap_chain: SwapChain,
    config: wgpu::SurfaceConfiguration,
    /// The window's raw handles, live while this value is, as [`Device::surface`]'s caller
    /// promised.
    handles: (RawDisplayHandle, RawWindowHandle),
    /// Why the surface was given up, while it is.
    given_up: Option<String>,
    /// The surface's losses since it last gave an image.
    losses_in_a_row: u32,
    /// Whether the surface is configured before its next image is taken: after it is resized, made
    /// again, outdated, suboptimal, or an image not presented. wgpu refuses to configure a surface
    /// while one of its images is held, so it waits for the next image.
    unconfigured: bool,
    /// The alpha that the surface takes while its window is opaque.
    opaque: wgpu::CompositeAlphaMode,
    /// Whether the surface offers premultiplied alpha, which a translucent window takes.
    premultiplied: bool,
}

/// What a window's surface is made again with on a device that replaces a lost one: the window's
/// raw handles, its images' size, and whether they are translucent.
pub(crate) struct Remade {
    handles: (RawDisplayHandle, RawWindowHandle),
    size: [u32; 2],
    translucent: bool,
}

/// A frame's image, drawn, to be presented once the platform's signal is asked for
/// ([`Device::present`]), or discarded ([`Surface::discard`]).
pub(crate) struct Drawn(wgpu::SurfaceTexture);

impl Device {
    /// Opens a device that can draw into the window of the raw handles `handles`, and that window's
    /// surface, configured at `size`, in physical pixels.
    ///
    /// # Safety
    ///
    /// `handles` are a live display and a window of it, which outlive the surface returned.
    #[expect(unsafe_code, reason = "its caller keeps the raw handles live")]
    pub(crate) unsafe fn new(
        handles: (RawDisplayHandle, RawWindowHandle),
        size: [u32; 2],
    ) -> Result<(Self, Surface), GpuError> {
        #[expect(unsafe_code, reason = "the device draws on the window's raw handles")]
        // SAFETY: the caller keeps the handles live while the surface returned lives.
        unsafe {
            Self::open(crate::instance::instance(), handles, size, None)
        }
    }

    /// Replaces this device, lost, with a new one that draws into the windows of `windows`, each
    /// as its surface was ([`Surface::remade_with`]), its alpha kept where the new surface offers
    /// it: the adapter that `new` would choose for the first, the lost
    /// device's again after a reset of the driver; each window's surface made again on it, in
    /// their order. Every object of the lost device goes first, its renderer with it, its windows'
    /// surfaces dropped by the caller before: Direct3D 12 opens no device on an adapter while a
    /// removed one lives in the process.
    ///
    /// # Errors
    ///
    /// When no device opens or a window's surface cannot be made, and when the only adapter left
    /// draws on the processor where the lost device did not.
    ///
    /// # Safety
    ///
    /// As [`Device::new`], for each window's handles.
    #[expect(unsafe_code, reason = "its caller keeps the raw handles live")]
    pub(crate) unsafe fn restore(
        self,
        windows: &[Remade],
    ) -> Result<(Self, Vec<Surface>), GpuError> {
        let Self {
            renderer,
            queue,
            device,
            adapter,
            instance,
            software,
            ..
        } = self;
        drop(renderer);
        drop(queue);
        drop(device);
        drop(adapter);
        let Some((first, rest)) = windows.split_first() else {
            return Err(GpuError("no window to draw into".to_owned()));
        };
        #[expect(unsafe_code, reason = "the device draws on the windows' raw handles")]
        // SAFETY: the caller keeps the handles live while the surfaces returned live.
        let (device, mut surface) =
            unsafe { Self::open(instance, first.handles, first.size, Some(software)) }?;
        surface.set_translucent(first.translucent);
        let mut surfaces = vec![surface];
        for each in rest {
            #[expect(unsafe_code, reason = "the device draws on the windows' raw handles")]
            // SAFETY: as above.
            let mut surface = unsafe { device.surface(each.handles, each.size) }?;
            surface.set_translucent(each.translucent);
            surfaces.push(surface);
        }
        Ok((device, surfaces))
    }

    /// Makes the surface of the window of `handles` with `instance`, opens the device that draws
    /// into it and configures it at `size`. A device that replaces a lost one, of which
    /// `replaces_software` says whether it drew on the processor, refuses an adapter on the
    /// processor after one that was not.
    ///
    /// # Safety
    ///
    /// As [`Device::new`]: `handles` outlive the surface returned.
    #[expect(unsafe_code, reason = "its caller keeps the raw handles live")]
    unsafe fn open(
        instance: wgpu::Instance,
        handles: (RawDisplayHandle, RawWindowHandle),
        size: [u32; 2],
        replaces_software: Option<bool>,
    ) -> Result<(Self, Surface), GpuError> {
        #[expect(
            unsafe_code,
            reason = "wgpu makes a surface on the window's raw handles"
        )]
        // SAFETY: the caller keeps the handles live while the surface returned lives.
        let window = unsafe { surface_of(&instance, handles) }?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference:
                wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::LowPower),
            compatible_surface: Some(&window),
            ..Default::default()
        }))
        .map_err(|cause| error("no GPU can draw into the window", cause))?;
        let info = adapter.get_info();
        let software = info.device_type == wgpu::DeviceType::Cpu;
        if replaces_software == Some(false) && software {
            return Err(GpuError(format!(
                "the only adapter left, {}, draws on the processor, where the lost device did not",
                info.name
            )));
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("uwui-desktop"),
            required_limits: adapter.limits(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|cause| error("the GPU's device cannot be opened", cause))?;
        let lost = Arc::new(AtomicBool::new(false));
        device.set_device_lost_callback({
            let lost = Arc::clone(&lost);
            move |reason, message| {
                lost.store(true, Ordering::Release);
                tracing::error!(?reason, %message, "the GPU's device is lost");
            }
        });
        // wgpu's own handler panics; an error of the GPU is told, and the frame goes on. Once the
        // device is lost, wgpu refuses what uses it, which tells nothing more (ADR-0103).
        device.on_uncaptured_error(Arc::new({
            let lost = Arc::clone(&lost);
            move |error| {
                if lost.load(Ordering::Acquire) {
                    tracing::debug!(%error, "an error of the lost GPU device");
                } else {
                    tracing::error!(%error, "an error of the GPU");
                }
            }
        }));
        let capabilities = window.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .ok_or_else(|| {
                error(
                    "the window offers no sRGB format",
                    format!("{:?}", capabilities.formats),
                )
            })?;
        // The canvas blends through a view of the image without its encoding: Vulkan allows it
        // with `VK_KHR_swapchain_mutable_format`.
        if !adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)
        {
            return Err(GpuError(
                "the GPU cannot view the window's image without its sRGB encoding".to_owned(),
            ));
        }
        let renderer = UiRenderer::new(&device, &queue, format)
            .map_err(|cause| error("the interface's renderer cannot be made", cause))?;
        let made = Self {
            renderer,
            queue,
            device,
            adapter,
            instance,
            format,
            software,
            lost,
            lose_at_draw: false,
            described: format!(
                "{}, driver {} {}, {:?}",
                info.name, info.driver, info.driver_info, info.backend
            ),
        };
        let surface = made.configured(window, handles, size)?;
        tracing::info!(
            adapter = %info.name,
            api = ?info.backend,
            ?format,
            present_mode = ?surface.config.present_mode,
            "the windows' device"
        );
        Ok((made, surface))
    }

    /// Makes the surface of another window, of the raw handles `handles`, on this device,
    /// configured at `size`, in physical pixels.
    ///
    /// # Errors
    ///
    /// When the surface cannot be made, the device's adapter cannot draw into it, or it offers not
    /// the device's format.
    ///
    /// # Safety
    ///
    /// As [`Device::new`]: `handles` outlive the surface returned.
    #[expect(unsafe_code, reason = "its caller keeps the raw handles live")]
    pub(crate) unsafe fn surface(
        &self,
        handles: (RawDisplayHandle, RawWindowHandle),
        size: [u32; 2],
    ) -> Result<Surface, GpuError> {
        #[expect(
            unsafe_code,
            reason = "wgpu makes a surface on the window's raw handles"
        )]
        // SAFETY: the caller keeps the handles live while the surface returned lives.
        let window = unsafe { surface_of(&self.instance, handles) }?;
        if !self.adapter.is_surface_supported(&window) {
            return Err(GpuError(
                "the windows' GPU cannot draw into this window".to_owned(),
            ));
        }
        self.configured(window, handles, size)
    }

    /// `window`'s surface of the raw handles `handles`, configured at `size` in the device's format.
    fn configured(
        &self,
        window: wgpu::Surface<'static>,
        handles: (RawDisplayHandle, RawWindowHandle),
        size: [u32; 2],
    ) -> Result<Surface, GpuError> {
        let capabilities = window.get_capabilities(&self.adapter);
        if !capabilities.formats.contains(&self.format) {
            return Err(error(
                "the window offers not the device's format",
                format!("{:?} among {:?}", self.format, capabilities.formats),
            ));
        }
        // Presenting never waits under Mailbox, where the surface offers it (ADR-0021).
        let present_mode = if capabilities
            .present_modes
            .contains(&wgpu::PresentMode::Mailbox)
        {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        let opaque = if capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::Opaque)
        {
            wgpu::CompositeAlphaMode::Opaque
        } else {
            wgpu::CompositeAlphaMode::Auto
        };
        // wgpu's `Auto` never chooses it: asked by name.
        let premultiplied = capabilities
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.format,
            width: size[0].max(1),
            height: size[1].max(1),
            present_mode,
            color_space: wgpu::SurfaceColorSpace::Auto,
            desired_maximum_frame_latency: 2,
            alpha_mode: opaque,
            view_formats: vec![self.format.remove_srgb_suffix()],
        };
        let ((), refused) =
            within_error_scopes(&self.device, || window.configure(&self.device, &config));
        if let Some(refused) = refused {
            return Err(error("the window's surface cannot be configured", refused));
        }
        Ok(Surface {
            swap_chain: SwapChain::new(window),
            config,
            handles,
            given_up: None,
            losses_in_a_row: 0,
            unconfigured: false,
            opaque,
            premultiplied,
        })
    }

    /// The adapter, its driver and its API, as a crash report tells them.
    pub(crate) fn described(&self) -> &str {
        &self.described
    }

    /// Whether the adapter draws on the processor: the lowest tier, whose windows' frames are solid
    /// unless the host forces their shadow.
    pub(crate) fn software(&self) -> bool {
        self.software
    }

    /// Whether the device is lost, and must be replaced ([`Device::restore`]).
    pub(crate) fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    /// Loses the device on purpose in the next draw, while it holds its image, before its
    /// submission, as a reset of the driver found there would: the door of the tests
    /// ([`Window::lose_device`](crate::Window::lose_device)).
    pub(crate) fn lose_at_next_draw(&mut self) {
        self.lose_at_draw = true;
    }

    /// Draws `list`, laid out with `fonts`, into `image` over a clear one, and submits it: cleared
    /// black, or with its window's color by the canvas where the list draws a window; then
    /// `person`, what the person's roots draw ([`Ui::person_frame`]), over it, in a pass and a
    /// submission of its own, after which alone the image holds them.
    ///
    /// [`Ui::person_frame`]: uwui::tree::Ui::person_frame
    ///
    /// # Errors
    ///
    /// When the GPU's memory cannot hold what the frame draws: the image is drawn in part, and the
    /// host does not present it. A device lost meanwhile is no error: wgpu drops what it refuses
    /// then, and [`Device::lost`] tells it.
    pub(crate) fn draw(
        &mut self,
        image: wgpu::SurfaceTexture,
        fonts: &Fonts,
        list: &DisplayList,
        person: Option<&DisplayList>,
    ) -> (Drawn, Result<(), GpuError>) {
        let mut drawn = self.draw_over(&image.texture, fonts, list, true);
        if let Some(person) = person
            && !self.lost()
        {
            drawn = drawn.and(self.draw_over(&image.texture, fonts, person, false));
        }
        (Drawn(image), drawn)
    }

    /// Draws `list` into `target`, cleared first where it is the `first` drawn there and does not
    /// clear it itself, and submits it; the device lost before the submission where the tests
    /// asked it. A submission of its own for each list: the renderer draws again only once its
    /// encoder was submitted.
    fn draw_over(
        &mut self,
        target: &wgpu::Texture,
        fonts: &Fonts,
        list: &DisplayList,
        first: bool,
    ) -> Result<(), GpuError> {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("uwui-desktop frame"),
            });
        // The canvas clears it itself with the window's color: no pass of its own then.
        if first && list.window().is_none() {
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("uwui-desktop clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        let mut context = DrawContext {
            device: &self.device,
            queue: &self.queue,
            encoder: &mut encoder,
        };
        let drawn = self
            .renderer
            .draw(&mut context, fonts, list, |_| None, target)
            .map(|_| ())
            .map_err(|cause| error("the frame cannot be drawn whole", cause));
        if std::mem::take(&mut self.lose_at_draw) {
            self.lost.store(true, Ordering::Release);
            self.device.destroy();
        }
        self.queue.submit([encoder.finish()]);
        drawn
    }

    /// Presents a frame's image: on Wayland, the driver commits the window's surface.
    pub(crate) fn present(&mut self, drawn: Drawn) {
        self.queue.present(drawn.0);
    }
}

impl Surface {
    /// The host presented the image that it numbers `image`, the present ended at `ended`: DXGI's
    /// statistics tell later when it showed ([`Surface::told`]). Nothing on another API.
    pub(crate) fn presented(&mut self, image: u64, ended: Instant) {
        if let Some(number) = self.swap_chain.last_present() {
            self.swap_chain.statistics.presented(number, image, ended);
        }
    }

    /// The last image shown, where DXGI's statistics tell it and it was not told before; none on
    /// another API.
    pub(crate) fn told(&mut self) -> Option<Told> {
        match self.swap_chain.reading()? {
            Ok(reading) => self.swap_chain.statistics.told(reading),
            Err(Disjoint) => {
                self.swap_chain.statistics.disjoint();
                None
            }
        }
    }

    /// Whether the surface is given up, and must be made again ([`Surface::make_again`]).
    pub(crate) fn given_up(&self) -> bool {
        self.given_up.is_some()
    }

    /// What a device that replaces a lost one makes the surface again with ([`Device::restore`]).
    pub(crate) fn remade_with(&self) -> Remade {
        Remade {
            handles: self.handles,
            size: [self.config.width, self.config.height],
            translucent: self.translucent(),
        }
    }

    /// Whether the surface offers premultiplied alpha, through which its window may show what lies
    /// behind it.
    pub(crate) fn offers_translucency(&self) -> bool {
        self.premultiplied
    }

    /// Whether the window's images show what lies behind it: premultiplied.
    fn translucent(&self) -> bool {
        self.config.alpha_mode == wgpu::CompositeAlphaMode::PreMultiplied
    }

    /// Makes the window's images premultiplied from the next frame, where `translucent` and the
    /// surface offers it; opaque otherwise.
    pub(crate) fn set_translucent(&mut self, translucent: bool) {
        let alpha_mode = if translucent && self.premultiplied {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else {
            self.opaque
        };
        if alpha_mode != self.config.alpha_mode {
            self.config.alpha_mode = alpha_mode;
            self.unconfigured = true;
        }
    }

    /// Gives the surface up, for `reason`: it shows no image until it is made again.
    pub(crate) fn give_up(&mut self, reason: impl Into<String>) {
        let reason = reason.into();
        tracing::error!(%reason, "the window's surface is given up");
        self.given_up = Some(reason);
    }

    /// Makes the surface given up again, on the same window, with `device`, to be configured
    /// before its next image; nothing for a surface that is not given up.
    ///
    /// # Errors
    ///
    /// When the graphics API cannot make it: it stays given up.
    pub(crate) fn make_again(&mut self, device: &Device) -> Result<(), GpuError> {
        if self.given_up.is_none() {
            return Ok(());
        }
        self.remake(device)?;
        tracing::warn!("the window's surface, given up, is made again");
        self.given_up = None;
        self.losses_in_a_row = 0;
        Ok(())
    }

    /// Makes the window's surface again, configured before its first image. The old one goes, its
    /// last image released, before the new one is configured: a window has one swap chain at a
    /// time on Vulkan.
    fn remake(&mut self, device: &Device) -> Result<(), GpuError> {
        self.swap_chain.release_image();
        #[expect(
            unsafe_code,
            reason = "wgpu makes a surface on the window's raw handles"
        )]
        // SAFETY: `Device::surface`'s caller keeps the handles live while this value lives, which
        // drops its swap chain first.
        let surface = unsafe { surface_of(&device.instance, self.handles) }?;
        self.swap_chain = SwapChain::new(surface);
        self.unconfigured = true;
        Ok(())
    }

    /// Configures the surface on `device`, its last image released first: wgpu's refusal, if it
    /// refuses.
    fn configure(&mut self, device: &Device) -> Result<(), wgpu::Error> {
        self.swap_chain.release_image();
        let (surface, config) = (&self.swap_chain.surface, &self.config);
        match within_error_scopes(&device.device, || surface.configure(&device.device, config)) {
            ((), Some(refused)) => Err(refused),
            ((), None) => Ok(()),
        }
    }

    /// Sizes the window's images at `size`, in physical pixels, from the next frame.
    pub(crate) fn resize(&mut self, size: [u32; 2]) {
        let size = size.map(|side| side.max(1));
        if size != [self.config.width, self.config.height] {
            self.config.width = size[0];
            self.config.height = size[1];
            self.unconfigured = true;
        }
    }

    /// Takes the window's next image on `device`, if the surface gives one now ([`Acquired`]), the
    /// frame drawing nothing otherwise. A surface lost, or whose configuration the graphics
    /// API refuses, is made again at once, and given up at its fourth loss in a row without an
    /// image between (`docs/adr/0025-giving-up-a-lost-surface.md`).
    ///
    /// # Errors
    ///
    /// When the device is lost, or the surface given up: the host makes them again.
    pub(crate) fn acquire(&mut self, device: &Device) -> Result<Acquired, Loss> {
        for _ in 0..2 {
            if device.lost() {
                return Err(Loss::Device);
            }
            if self.given_up() {
                return Err(Loss::Surface);
            }
            if self.unconfigured {
                match self.configure(device) {
                    Ok(()) => self.unconfigured = false,
                    // Configuring waits for the GPU, which may find the loss.
                    Err(_) if device.lost() => return Err(Loss::Device),
                    Err(refused) => {
                        tracing::warn!(%refused, "the window's surface cannot be configured");
                        self.lost(device, Some(refused.to_string()));
                        continue;
                    }
                }
            }
            let texture = match self.swap_chain.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture) => texture,
                wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                    // Drawn as it is; the surface is configured again before the next image.
                    self.unconfigured = true;
                    texture
                }
                wgpu::CurrentSurfaceTexture::Outdated => {
                    self.unconfigured = true;
                    continue;
                }
                wgpu::CurrentSurfaceTexture::Lost => {
                    self.lost(device, None);
                    continue;
                }
                wgpu::CurrentSurfaceTexture::Occluded => return Ok(Acquired::Hidden),
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Validation => {
                    break;
                }
            };
            self.losses_in_a_row = 0;
            self.swap_chain.image = Some(texture.texture.clone());
            return Ok(Acquired::Image(texture));
        }
        if device.lost() {
            return Err(Loss::Device);
        }
        Ok(Acquired::Late)
    }

    /// The surface was lost, or its configuration `refused`: it is made again on `device`, or given
    /// up when it cannot be, or when the losses follow one another without an image between.
    fn lost(&mut self, device: &Device, refused: Option<String>) {
        self.losses_in_a_row += 1;
        if self.losses_in_a_row > MAX_LOSSES_IN_A_ROW {
            let mut reason =
                format!("it was lost again {MAX_LOSSES_IN_A_ROW} times after being made again");
            if let Some(refused) = refused {
                reason.push_str(&format!(
                    ", the last because its configuration was refused: {refused}"
                ));
            }
            self.give_up(reason);
            return;
        }
        match self.remake(device) {
            Ok(()) => tracing::warn!("the window's surface was lost; it is made again"),
            Err(cause) => self.give_up(format!("it cannot be made again: {cause}")),
        }
    }

    /// Drops a frame's image without presenting it: the window keeps showing the image before. On
    /// Vulkan, wgpu's discard gives the image back to nothing, so the surface is configured again
    /// before the next image, which gives the swap chain its images back; not on a lost device,
    /// which the host replaces.
    pub(crate) fn discard(&mut self, drawn: Drawn, device: &Device) {
        drop(drawn.0);
        if !device.lost() {
            self.unconfigured = true;
        }
    }
}

/// Makes the surface of the window of `handles` with `instance`.
///
/// # Safety
///
/// `handles` are a live display and a window of it, which outlive the surface returned.
#[expect(unsafe_code, reason = "its caller keeps the raw handles live")]
unsafe fn surface_of(
    instance: &wgpu::Instance,
    (display, window): (RawDisplayHandle, RawWindowHandle),
) -> Result<wgpu::Surface<'static>, GpuError> {
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(display),
        raw_window_handle: window,
    };
    #[expect(
        unsafe_code,
        reason = "wgpu makes a surface on the platform's raw handles"
    )]
    // SAFETY: the caller keeps the handles live while the surface lives.
    unsafe { instance.create_surface_unsafe(target) }
        .map_err(|cause| error("the window's surface cannot be made", cause))
}

/// Runs `run` inside error scopes of validation and of internal errors on `device`: what it returns,
/// and the first error that either caught. Adapted from the engine's `within_error_scopes`
/// (`crates/slime-gfx/src/gpu.rs`), under uwui's licence (ADR-0270).
fn within_error_scopes<T>(
    device: &wgpu::Device,
    run: impl FnOnce() -> T,
) -> (T, Option<wgpu::Error>) {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let result = run();
    // Scopes are popped in the reverse order of their pushes.
    let internal = pollster::block_on(internal.pop());
    let validation = pollster::block_on(validation.pop());
    (result, internal.or(validation))
}
