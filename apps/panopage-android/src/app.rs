//! The interface with what a phone adds: typed text from the on-screen keyboard, Back, the
//! system bars, and a size that fits a narrow screen.

use pdfcraft_engine::print::spool;
use pdfcraft_ui_egui::{MIN_WINDOW_SIZE, OsEvent, PdfCraftApp};
use psg_android::Event;
use winit::platform::android::activity::AndroidApp;

/// The one printer the Print dialog lists: Android's own print screen, where the user picks the
/// real one.
const ANDROID_PRINTER: &str = "Android";

/// The narrowest and the lowest screen, in points, the interface is laid out for: a common phone,
/// upright and on its side. On a smaller one it is drawn smaller, down to [`MIN_SCALE`].
const SMALLEST: f32 = 400.0;
/// Fits 300 points, a phone from ten years ago or a narrow half of a split screen.
const MIN_SCALE: f32 = 0.75;

pub fn run(android: AndroidApp) -> eframe::Result {
    let mut native = eframe::NativeOptions {
        android_app: Some(android),
        // HOME is the app's own folder (MainActivity).
        persistence_path: std::env::home_dir().map(|home| home.join("app.ron")),
        ..Default::default()
    };
    // As on the desktop (apps/psg-pdf): Panopage finds its own fallback face.
    native.system_font_fallback = false;
    choose_renderer(&mut native);
    eframe::run_native(
        pdfcraft_ui_egui::brand::APP_NAME,
        native,
        Box::new(|cc| {
            let mut app = PdfCraftApp::new();
            let saved = cc.storage.and_then(|s| s.get_string("pdfcraft"));
            if let Some(json) = &saved {
                app.restore(json);
            }
            // As any app from a store does: a phone has no other sign of a new version. Preferences
            // turn it off. The emulator test must not depend on what is released.
            app.set_startup_update_check(std::env::var_os("PANOPAGE_CONTROL").is_none());
            if psg_android::can_install_updates() {
                app.set_system_installer(std::sync::Arc::new(psg_android::install_update));
            }
            app.printer_source = Some(std::sync::Arc::new(printers));
            app.spooler = Some(std::sync::Arc::new(print));
            app.os_key_store_ids = false;
            app.touch = true;
            app.share = Some(std::sync::Arc::new(psg_android::share));
            if let Some(dir) = pdfcraft_ui_egui::RecoveryStore::default_dir() {
                app.enable_recovery(pdfcraft_ui_egui::RecoveryStore::new(dir));
            }
            app.ocr_verify.dictionary_dir = pdfcraft_ui_egui::default_dictionary_dir();
            if let Some(state) = &cc.wgpu_render_state {
                let adapter = state.adapter.get_info();
                log::info!("renderer: wgpu; adapter: {} ({:?}, {:?})", adapter.name, adapter.device_type, adapter.backend);
            }
            if let Some(file) = std::env::var_os("PANOPAGE_CONTROL") {
                let client = app.attach_control(&cc.egui_ctx);
                write_control_file(std::path::Path::new(&file), &pdfcraft_ui_egui::control::serve(client)?)?;
            }
            let ctx = cc.egui_ctx.clone();
            psg_android::set_waker(move || ctx.request_repaint());
            let opened: std::rc::Rc<std::cell::RefCell<Vec<OsEvent>>> = std::rc::Rc::default();
            let arrived = opened.clone();
            app.os_events = Some(Box::new(move || arrived.take()));
            app.reopen_last_files(&[]);
            Ok(Box::new(Phone {
                app,
                opened,
                typing: None,
                around: psg_android::Around::default(),
                insets: [0.0; 4],
                text_scale: 1.0,
                density: None,
                dark: None,
                first_start: saved.is_none(),
            }))
        }),
    )
}

/// Draws with Vulkan where the phone's GPU has it, and otherwise with eframe's own OpenGL renderer.
///
/// Decided before the window exists, because one window takes one of the two: once Vulkan has been
/// tried on it, Android refuses it to OpenGL (`BadAlloc`), and wgpu, which by default tries both,
/// ended the app there.
fn choose_renderer(native: &mut eframe::NativeOptions) {
    use eframe::wgpu;
    let vulkan = wgpu::Backends::VULKAN;
    let mut only_vulkan = wgpu::InstanceDescriptor::new_without_display_handle();
    only_vulkan.backends = vulkan;
    let adapters = pollster::block_on(wgpu::Instance::new(only_vulkan).enumerate_adapters(vulkan));
    // What egui asks of a device; a software Vulkan is slower than the phone's own OpenGL.
    let draws = |a: &wgpu::Adapter| a.get_info().device_type != wgpu::DeviceType::Cpu && a.limits().max_texture_dimension_2d >= 8192;
    if adapters.iter().any(draws)
        && let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut native.wgpu_options.wgpu_setup
    {
        native.renderer = eframe::Renderer::Wgpu;
        setup.instance_descriptor.backends = vulkan;
    } else {
        native.renderer = eframe::Renderer::Glow;
    }
    log::info!("renderer: {} ({} Vulkan adapters)", native.renderer, adapters.len());
}

/// Where the test finds the control channel (`pdfcraft_ui_egui::control`): in the app's own folder,
/// readable by the app alone. Set only in a debuggable package (`MainActivity.onCreate`).
fn write_control_file(path: &std::path::Path, channel: &pdfcraft_ui_egui::control::Endpoint) -> std::io::Result<()> {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    file.write_all(serde_json::json!({ "port": channel.port, "token": channel.token }).to_string().as_bytes())
}

fn printers() -> Vec<spool::Printer> {
    vec![spool::Printer { name: ANDROID_PRINTER.into(), description: String::new(), default: true, two_sided: None }]
}

/// Hands the print-ready PDF to Android's print screen. Copies, colour and two-sided are chosen
/// there.
fn print(pdf: &[u8], job: &spool::Job) -> Result<String, String> {
    let dir = std::env::temp_dir().join("print");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Android reads the file once its user has chosen, perhaps after the next job was made; the
    // activity deletes it.
    static JOBS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = dir.join(format!("job-{}.pdf", JOBS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
    psg_android::print(&path, &job.title)?;
    Ok(ANDROID_PRINTER.into())
}

struct Phone {
    app: PdfCraftApp,
    /// Files other apps asked to open, for the app's `os_events`.
    opened: std::rc::Rc<std::cell::RefCell<Vec<OsEvent>>>,
    /// The text field the keyboard is up for: its owner and that owner's focus generation.
    typing: Option<(egui::Id, u64)>,
    /// The text around that field's cursor.
    around: psg_android::Around,
    /// In pixels: left, top, right, bottom.
    insets: [f32; 4],
    /// Android's own Font size setting.
    text_scale: f32,
    /// Pixels per point, from the activity: winit keeps the one the app started with.
    density: Option<f32>,
    /// Whether the system bars' icons were last set for a dark background.
    dark: Option<bool>,
    /// No settings were saved yet, and the ones for this screen haven't been chosen.
    first_start: bool,
}

impl eframe::App for Phone {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.take_android_events(raw);
        self.fit_screen(ctx, raw);
        self.take_back(ctx, raw);
        self.app.raw_input_hook(ctx, raw);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.app.ui(ui, frame);
        self.follow_text_field(ui.ctx());
        self.colour_system_bars(ui.ctx());
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.app.save(storage);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.app.on_exit(gl);
    }

    /// Also what shows behind the system bars.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

fn key(key: egui::Key) -> [egui::Event; 2] {
    [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE })
}

impl Phone {
    fn take_android_events(&mut self, raw: &mut egui::RawInput) {
        for event in psg_android::take_events() {
            match event {
                Event::Open(path) => self.opened.borrow_mut().push(OsEvent::Open(vec![path.to_string_lossy().into_owned()])),
                Event::OpenFailed(name, error) => {
                    if let Ok(mut failed) = self.app.failed_inbox.lock() {
                        failed.push((name, error));
                    }
                }
                Event::Commit(text) => {
                    self.around.typed(&text);
                    raw.events.push(egui::Event::Ime(egui::ImeEvent::Commit(text)));
                }
                Event::Compose(text) => raw.events.push(egui::Event::Ime(egui::ImeEvent::Preedit { text, active_range_chars: None })),
                Event::Delete(before, after) => raw.events.push(self.delete(before, after)),
                Event::DeleteUtf16(before, after) => {
                    let (before, after) = self.around.characters(before, after);
                    raw.events.push(self.delete(before, after));
                }
                Event::Enter => raw.events.extend(key(egui::Key::Enter)),
                Event::Insets(insets) => self.insets = insets,
                Event::TextScale(scale) => self.text_scale = scale,
                Event::Density(density) => self.density = Some(density),
            }
        }
    }

    fn delete(&mut self, before_chars: usize, after_chars: usize) -> egui::Event {
        self.around.deleted(before_chars, after_chars);
        egui::Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars, after_chars })
    }

    /// Keeps the interface clear of the bars and the keyboard, and small enough for the screen, now:
    /// a phone turns, a foldable opens, a split screen is dragged.
    fn fit_screen(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let native = raw.viewport().native_pixels_per_point.unwrap_or(1.0).max(0.1);
        if let Some(screen) = raw.screen_rect {
            // `screen_rect` is in points at the zoom of the frame before.
            let size = screen.size() * ctx.zoom_factor();
            let fits = size.min_elem() / SMALLEST;
            // What a size on this screen is on winit's.
            let now = self.density.map_or(1.0, |density| density / native);
            let scale = (self.text_scale * now).min(fits).max(MIN_SCALE * now);
            // `fits` is never twice quite the same, and each new size lays everything out again.
            if (scale - self.app.system_text_scale).abs() > 0.002 {
                self.app.system_text_scale = scale;
            }
            if std::mem::take(&mut self.first_start) && size.x / now < MIN_WINDOW_SIZE[0] {
                self.start_on_a_phone();
            }
        }
        let [left, top, right, bottom] = self.insets.map(|pixels| pixels / (native * ctx.zoom_factor()));
        raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left, right, top, bottom }));
    }

    /// The first start on a phone: documents open for reading, as wide as the screen. The user's
    /// own choices are kept from then on.
    fn start_on_a_phone(&mut self) {
        for (option, value) in [("default-mode", "read"), ("mode", "read"), ("default-zoom", "fit-width"), ("left", "closed")] {
            if let Err(e) = self.app.set_option(option, value) {
                log::warn!("first start, {option} {value}: {e}");
            }
        }
    }

    /// Android's Back closes what is on top, then the document's view, then leaves the app.
    fn take_back(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let mut pressed = false;
        raw.events.retain(|event| match event {
            egui::Event::Key { key: egui::Key::BrowserBack, pressed: down, .. } => {
                pressed |= down;
                false
            }
            _ => true,
        });
        if !pressed {
            return;
        }
        if self.app.escape_closes_something(ctx) {
            raw.events.extend(key(egui::Key::Escape));
        } else if !self.app.leave_document()
            && let Err(e) = psg_android::go_to_background()
        {
            log::warn!("Back: {e}");
        }
    }

    /// Shows the keyboard while a text field has the focus, and again when it is tapped after the
    /// user put the keyboard away.
    fn follow_text_field(&mut self, ctx: &egui::Context) {
        let field = ctx.output(|o| o.ime.as_ref().map(|ime| (ime.owner, ime.context_generation, ime.rect)));
        self.around = ctx
            .output(|o| {
                let around = o.ime.as_ref()?.surrounding_text.available()?;
                let (from, to) = (around.cursor.min(around.anchor), around.cursor.max(around.anchor));
                Some(psg_android::Around::new(around.text.get(..from)?, around.text.get(to..)?))
            })
            .unwrap_or_default();
        let typing = field.map(|(owner, generation, _)| (owner, generation));
        let tapped =
            field.is_some_and(|(_, _, rect)| ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))));
        if typing != self.typing || tapped {
            self.typing = typing;
            if let Err(e) = psg_android::show_keyboard(typing.is_some()) {
                log::warn!("on-screen keyboard: {e}");
            }
        }
    }

    fn colour_system_bars(&mut self, ctx: &egui::Context) {
        let dark = ctx.global_style().visuals.dark_mode;
        if self.dark != Some(dark) {
            self.dark = Some(dark);
            if let Err(e) = psg_android::colour_system_bars(dark) {
                log::warn!("system bars: {e}");
            }
        }
    }
}
