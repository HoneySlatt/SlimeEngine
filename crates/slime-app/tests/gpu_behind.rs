//! A windowed run on a GPU slower than the frames asked of it, where each image takes longer than
//! the second that wgpu waits for the window's images on Direct3D 12: the images must not queue up
//! behind one another (`docs/adr/0344-images-that-never-queue-up.md`). On WARP, the GPU of CI's
//! Windows runner, which the processor imitates, a run draws images calibrated to take 1.2 s at
//! least, for ten seconds, then:
//!
//! - `input`: the pointer moves, and an image drawn after that is finished within a few images'
//!   time; until then, moves sent every so often, the window resized meanwhile, each reach the
//!   presentation at once, the loop waiting for the GPU without holding the window's events back;
//! - `minimized`: the window is minimized, and the GPU has nothing left to draw as soon;
//! - `stopped`, whose images take 4 s: a thread asks the run to stop through its waker, as the
//!   editor's Play asks its game, and the process ends long before the GPU finishes them.
//!
//! Before the bound, about one more image waited at each second.
//!
//! The windowing library creates its event loop on the main thread only, once a process: this
//! program has no harness, and runs itself again for each scenario. Compiled out elsewhere than on
//! Windows: lavapipe, the driver of the Linux checks, finishes each image as it is presented, so
//! nothing ever waits there.

fn main() {
    #[cfg(windows)]
    windows::main();
}

#[cfg(windows)]
mod windows {
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use slime_app::{AppConfig, AppError, Context, Presentation};
    use slime_color::LinearColor;
    use slime_gfx::{
        CullMode, FragmentState, Gpu, RenderPassDescriptor, RenderPipeline,
        RenderPipelineDescriptor, RenderTarget,
    };
    use slime_platform::{Event, WindowConfig};
    use slime_world::World;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, PostMessageW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
        WM_MOUSEMOVE,
    };

    const SCENARIO_ENV: &str = "SLIME_APP_TEST_SCENARIO";
    const SCENARIOS: [&str; 3] = ["input", "minimized", "stopped"];
    const TITLE: &str = "gpu behind";
    /// What the calibration aims at for an image: longer than the second after which wgpu gives an
    /// image that is not free; at four fifths of it, the calibration ends.
    const IMAGE: Duration = Duration::from_millis(1500);
    /// The same in `stopped`, whose end must not wait for one.
    const LONG_IMAGE: Duration = Duration::from_secs(4);
    /// The most that the process takes to end once asked to stop.
    const STOPPED: Duration = Duration::from_millis(2500);
    /// How long the run draws before the scenario's step.
    const DRAWN: Duration = Duration::from_secs(10);
    /// How many images' time the other scenarios' step may take: the image being drawn, the one
    /// behind it and the step's own, and one more for what else the machine does.
    const IMAGES: u32 = 4;
    /// The most that an event of the window waits before the presentation has it.
    const HEARD: Duration = Duration::from_millis(500);

    /// Triangles over the whole target, whose every pixel is long to compute.
    const SHADER: &str = "
        @vertex fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
            let corner = index % 3u;
            return vec4f(f32(corner & 1u) * 4.0 - 1.0, f32(corner >> 1u) * 4.0 - 1.0, 0.0, 1.0);
        }
        @fragment fn fs(@builtin(position) at: vec4f) -> @location(0) vec4f {
            var value = at.x * 0.013 + at.y * 0.017;
            for (var turn = 0; turn < 256; turn++) {
                value = fract(sin(value * 12.9898 + 0.5) * 43758.547);
            }
            return vec4f(value, value, value, 1.0);
        }
    ";

    /// When the window's last posted move was posted.
    static POSTED: Mutex<Option<Instant>> = Mutex::new(None);
    /// Whether a thread asked the run to stop, its scenario over.
    static ASKED_TO_STOP: AtomicBool = AtomicBool::new(false);

    struct Behind {
        scenario: &'static str,
        pipeline: Option<RenderPipeline>,
        /// How many triangles each image draws.
        triangles: u32,
        /// When the first frame ran.
        start: Option<Instant>,
        /// The longest that a posted move took to reach the presentation.
        heard: Duration,
        /// Once the scenario's step came: when, and whether an image was drawn since.
        step: Option<(Instant, bool)>,
    }

    impl Behind {
        fn draw(&self, gpu: &Gpu, target: &RenderTarget, triangles: u32) {
            let pass = RenderPassDescriptor {
                target,
                clear: Some(LinearColor::BLACK),
                depth: None,
                timer: None,
                resolve: None,
            };
            let pipeline = self.pipeline.as_ref().expect("made at the start");
            gpu.render(&pass, |pass| {
                pass.set_pipeline(pipeline);
                pass.draw(0..3 * triangles);
            });
        }

        /// How long the GPU takes to draw `triangles` into `target`, alone.
        fn timed(&self, gpu: &Gpu, target: &RenderTarget, triangles: u32) -> Duration {
            gpu.wait_idle().expect("the device is not lost");
            let start = Instant::now();
            self.draw(gpu, target, triangles);
            gpu.wait_idle().expect("the device is not lost");
            start.elapsed()
        }

        /// Whether the run drew for long enough, on its first call past that.
        fn due(&self) -> bool {
            self.step.is_none() && self.start.is_some_and(|start| start.elapsed() >= DRAWN)
        }
    }

    impl Presentation for Behind {
        fn start(&mut self, ctx: &mut Context, _world: &World) -> Result<(), AppError> {
            let gpu = ctx.gpu().expect("a windowed run");
            let format = ctx.surface_format().expect("a windowed run");
            let size = ctx.window().expect("a windowed run").inner_size();
            let shader = gpu.create_shader_module("slow", SHADER)?;
            self.pipeline = Some(gpu.create_render_pipeline(&RenderPipelineDescriptor {
                label: "slow",
                shader: &shader,
                vertex_entry_point: "vs",
                vertex_layout: None,
                fragment: Some(FragmentState {
                    entry_point: "fs",
                    target_format: Some(format),
                    blend: None,
                }),
                bind_group_layouts: &[],
                depth: None,
                cull: CullMode::None,
                multisampled: false,
            })?);
            let target = gpu.create_render_target("calibrated", size.width, size.height, format)?;
            // The first draw compiles the shader for the processor.
            self.timed(gpu, &target, 1);
            self.triangles = 4;
            let mut took = self.timed(gpu, &target, self.triangles);
            let aimed = if self.scenario == "stopped" {
                LONG_IMAGE
            } else {
                IMAGE
            };
            let least = aimed * 4 / 5;
            for _ in 0..6 {
                if took >= least {
                    break;
                }
                let scale = aimed.as_secs_f64() / took.as_secs_f64().max(1e-4);
                self.triangles = (f64::from(self.triangles) * scale.min(64.0)).ceil() as u32;
                took = self.timed(gpu, &target, self.triangles);
            }
            assert!(took >= least, "an image takes {took:?}, too light to test");
            println!("image {}", took.as_millis());
            match self.scenario {
                "input" => drop(thread::spawn(move_the_pointer)),
                "stopped" => {
                    let waker = ctx.waker();
                    thread::spawn(move || {
                        thread::sleep(DRAWN);
                        println!("stopped {}", since_epoch().as_millis());
                        ASKED_TO_STOP.store(true, Ordering::Relaxed);
                        waker.wake();
                    });
                }
                _ => {}
            }
            Ok(())
        }

        fn on_event(&mut self, _ctx: &mut Context, event: &Event) -> bool {
            if let Event::CursorMoved { .. } = event
                && let Some(posted) = POSTED.lock().expect("no panic holds it").take()
            {
                self.heard = self.heard.max(posted.elapsed());
                if self.due() {
                    self.step = Some((posted, false));
                }
            }
            false
        }

        fn extract(&mut self, ctx: &mut Context, _world: &World) {
            self.start.get_or_insert_with(Instant::now);
            match self.scenario {
                // The image drawn after the move was presented: the GPU finishes it last.
                "input" => {
                    if let Some((moved, true)) = self.step {
                        let gpu = ctx.gpu().expect("a windowed run");
                        gpu.wait_idle().expect("the device is not lost");
                        println!("heard {}", self.heard.as_millis());
                        println!("took {}", moved.elapsed().as_millis());
                        ctx.request_exit();
                    }
                }
                "minimized" if self.due() => {
                    let gpu = ctx.gpu().expect("a windowed run").clone();
                    let asked = Instant::now();
                    self.step = Some((asked, false));
                    ctx.window().expect("a windowed run").minimize();
                    let waker = ctx.waker();
                    // Once the frame that asked is drawn.
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(300));
                        gpu.wait_idle().expect("the device is not lost");
                        println!("took {}", asked.elapsed().as_millis());
                        drop(gpu);
                        ASKED_TO_STOP.store(true, Ordering::Relaxed);
                        waker.wake();
                    });
                }
                _ => {}
            }
            // Read in a frame that the thread's wake asked for, whether or not it can be drawn.
            if ASKED_TO_STOP.load(Ordering::Relaxed) {
                ctx.request_exit();
            }
        }

        fn render(&mut self, ctx: &mut Context, target: &RenderTarget) {
            self.draw(ctx.gpu().expect("a windowed run"), target, self.triangles);
            if let Some((_, drawn)) = &mut self.step {
                *drawn = true;
            }
        }
    }

    fn since_epoch() -> Duration {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("a date after 1970")
    }

    /// Posts a move of the pointer to the window again and again, at intervals that fall anywhere
    /// in an image's time, as the person's mouse does; and makes the window wider twice, at the start of the run.
    fn move_the_pointer() {
        let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
        // Another place at each turn: winit drops a move to the same one.
        for place in (20..120).cycle() {
            thread::sleep(Duration::from_millis(370));
            // A move not heard yet keeps its time.
            POSTED
                .lock()
                .expect("no panic holds it")
                .get_or_insert_with(Instant::now);
            #[expect(unsafe_code, reason = "Win32's calls, through windows-sys")]
            // SAFETY: the title ends with a zero and outlives the call; posting to a window that
            // does not exist, or no longer, fails without harm.
            unsafe {
                let window = FindWindowW(std::ptr::null(), title.as_ptr());
                PostMessageW(window, WM_MOUSEMOVE, 0, place << 16 | place);
                if place == 23 || place == 27 {
                    let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
                    let width = 320 + place as i32;
                    SetWindowPos(window, std::ptr::null_mut(), 0, 0, width, 279, flags);
                }
            }
        }
    }

    pub fn main() {
        if let Ok(scenario) = std::env::var(SCENARIO_ENV) {
            let scenario = SCENARIOS
                .into_iter()
                .find(|&known| known == scenario)
                .expect("a scenario's name");
            return child(scenario);
        }
        // One after the other: they would share the processor that WARP draws with.
        let failures: Vec<String> = SCENARIOS
            .into_iter()
            .filter_map(|scenario| check(scenario).err())
            .collect();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    fn child(scenario: &'static str) {
        let config = AppConfig {
            window: Some(WindowConfig {
                title: TITLE.to_owned(),
                width: 320,
                height: 240,
            }),
            ..AppConfig::default()
        };
        let mut presentation = Behind {
            scenario,
            pipeline: None,
            triangles: 0,
            start: None,
            heard: Duration::ZERO,
            step: None,
        };
        slime_app::run(&mut (), &mut presentation, &config).expect("the run ends without an error");
    }

    /// Runs `scenario`, writes its times, and what was wrong with them.
    fn check(scenario: &str) -> Result<(), String> {
        let output = Command::new(std::env::current_exe().expect("the test's path"))
            .env(SCENARIO_ENV, scenario)
            .stderr(Stdio::inherit())
            .output()
            .expect("the test runs itself");
        let ended = since_epoch();
        let printed = String::from_utf8_lossy(&output.stdout);
        if !output.status.success() {
            return Err(format!("{scenario}: {}\n{printed}", output.status));
        }
        let told = |name: &str| {
            printed
                .lines()
                .find_map(|line| line.strip_prefix(name)?.trim().parse().ok())
                .map(Duration::from_millis)
                .ok_or_else(|| format!("{scenario}: no `{name}` in\n{printed}"))
        };
        let image = told("image")?;
        let took = match scenario {
            "stopped" => ended.saturating_sub(told("stopped")?),
            _ => told("took")?,
        };
        println!("test {scenario}: {took:?}, for images of {image:?}");
        let most = match scenario {
            "stopped" => STOPPED,
            _ => image * IMAGES,
        };
        if took > most {
            return Err(format!(
                "{scenario}: took {took:?}, more than {most:?}, for images of {image:?}"
            ));
        }
        if scenario == "input" {
            let heard = told("heard")?;
            println!("test {scenario}: moves heard within {heard:?}");
            if heard > HEARD {
                return Err(format!("{scenario}: a move was heard after {heard:?} only"));
            }
        }
        Ok(())
    }
}
