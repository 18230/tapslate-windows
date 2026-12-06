//! Tapslate for Windows: tray app, global shortcut, frozen-screen region selection, in-place translation.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod i18n;
mod settings;

use serde::Serialize;
use settings::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tapslate_core::image::{self, RgbaImage};
use tapslate_core::img::Rect;
use tapslate_core::ocr::{Models, Ocr};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

struct Shot { img: RgbaImage, png: Vec<u8> }

struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    ocr: Arc<Ocr>,
    shots: Mutex<Vec<Option<Shot>>>,
    results: Mutex<HashMap<String, Vec<u8>>>,
    cancel: Mutex<Arc<AtomicBool>>,
    capture_gen: AtomicU64,
    job: AtomicU64,
    open: AtomicBool,
    shortcut_error: Mutex<Option<String>>,
}

#[derive(Serialize)]
struct TrResult { url: String, orig: String, items: Vec<(String, String)>, ocr_ms: u128, llm_ms: u128, total_ms: u128, vision: bool }

fn png_fast(img: &RgbaImage) -> Vec<u8> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let mut out = Vec::with_capacity((img.width() * img.height()) as usize);
    let _ = PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::NoFilter)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8);
    out
}

/// Hands freed heap pages back to the OS (the allocator keeps them cached otherwise).
fn trim_memory() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetProcessHeap() -> *mut std::ffi::c_void;
            fn HeapCompact(heap: *mut std::ffi::c_void, flags: u32) -> usize;
            fn GetCurrentProcess() -> *mut std::ffi::c_void;
            fn SetProcessWorkingSetSize(p: *mut std::ffi::c_void, min: usize, max: usize) -> i32;
        }
        unsafe { HeapCompact(GetProcessHeap(), 0); SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
    }
}

fn close_overlays(app: &AppHandle) {
    let st = app.state::<AppState>();
    st.capture_gen.fetch_add(1, Ordering::SeqCst);
    st.cancel.lock().unwrap().store(true, Ordering::Relaxed);
    for (label, w) in app.webview_windows() { if label.starts_with("overlay") { let _ = w.destroy(); } }
    // Give the frozen screenshots and result images back right away (they are tens of MB on a 4K display).
    {
        let mut shots = st.shots.lock().unwrap();
        shots.clear();
        shots.shrink_to_fit();
    }
    {
        let mut results = st.results.lock().unwrap();
        results.clear();
        results.shrink_to_fit();
    }
    tapslate_core::text::trim_cache();
    st.open.store(false, Ordering::SeqCst);
    std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(500)); trim_memory(); });
}

/// Freezes every display: captures it at native resolution and covers it with a selection overlay.
fn start_capture(app: &AppHandle) {
    let st = app.state::<AppState>();
    if st.open.swap(true, Ordering::SeqCst) { close_overlays(app); return; }
    let gen = st.capture_gen.fetch_add(1, Ordering::SeqCst) + 1;
    // Load the OCR models while the user drags a region (they are dropped again after an idle minute).
    { let ocr = st.ocr.clone(); std::thread::spawn(move || { let _ = ocr.warm(); }); }
    let app = app.clone();
    std::thread::spawn(move || {
        let monitors = xcap::Monitor::all().unwrap_or_default();
        let mut caps = vec![];
        for m in &monitors {
            if app.state::<AppState>().capture_gen.load(Ordering::SeqCst) != gen { return; }
            if let Ok(img) = m.capture_image() {
                let x = m.x().unwrap_or(0); let y = m.y().unwrap_or(0);
                if let Some(img) = RgbaImage::from_raw(img.width(), img.height(), img.into_raw()) {
                    caps.push((x, y, img));
                }
            }
        }
        if app.state::<AppState>().capture_gen.load(Ordering::SeqCst) != gen { return; }
        if caps.is_empty() {
            // Nothing could be read (secure desktop / UAC prompt, lock screen, protected content):
            // say so in Settings instead of failing silently.
            app.state::<AppState>().open.store(false, Ordering::SeqCst);
            eprintln!("[cap] no display could be captured ({} monitors)", monitors.len());
            let a2 = app.clone();
            let _ = app.run_on_main_thread(move || capture_failed(&a2));
            return;
        }
        let pngs: Vec<Vec<u8>> = std::thread::scope(|s| {
            let hs: Vec<_> = caps.iter().map(|(_, _, img)| s.spawn(move || png_fast(img))).collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        if app.state::<AppState>().capture_gen.load(Ordering::SeqCst) != gen { return; }
        let origins: Vec<(i32, i32, u32, u32)> = caps.iter().map(|c| (c.0, c.1, c.2.width(), c.2.height())).collect();
        // Move the captures into the shots (no second copy of every display).
        let shots: Vec<Option<Shot>> = caps.into_iter().zip(pngs).map(|(c, png)| Some(Shot { img: c.2, png })).collect();
        {
            let st = app.state::<AppState>();
            if st.capture_gen.load(Ordering::SeqCst) != gen { return; }
            *st.shots.lock().unwrap() = shots;
        }
        let a2 = app.clone();
        let _ = app.run_on_main_thread(move || {
            let st = a2.state::<AppState>();
            if st.capture_gen.load(Ordering::SeqCst) != gen || !st.open.load(Ordering::SeqCst) {
                let mut shots = st.shots.lock().unwrap();
                shots.clear();
                shots.shrink_to_fit();
                return;
            }
            let tmons = a2.available_monitors().unwrap_or_default();
            for (i, (x, y, pw, ph)) in origins.iter().enumerate() {
                // Match the captured display to a window-system monitor in physical pixels.
                let m = tmons.iter().min_by_key(|m| {
                    let p = m.position(); let sz = m.size();
                    (p.x - x).abs() + (p.y - y).abs() + (sz.width as i32 - *pw as i32).abs() + (sz.height as i32 - *ph as i32).abs()
                });
                if let Some(m) = m { eprintln!("[cap] xcap {i}: origin=({x},{y}) px={pw}x{ph}; tauri: pos={:?} size={:?} scale={}", m.position(), m.size(), m.scale_factor()); }
                let (pos, size) = match m { Some(m) => (*m.position(), *m.size()), None => (PhysicalPosition::new(*x, *y), PhysicalSize::new(*pw, *ph)) };
                let b = WebviewWindowBuilder::new(&a2, format!("overlay{i}"), WebviewUrl::App(format!("overlay.html?i={i}").into()))
                    .decorations(false).transparent(true).resizable(false).always_on_top(true).skip_taskbar(true).shadow(false)
                    .visible(false).focused(true).title("Tapslate");
                if let Ok(w) = b.build() {
                    // Position first so WM_DPICHANGED lands before setting exact physical size.
                    let _ = w.set_position(pos); let _ = w.set_size(size);
                    eprintln!("[cap] window {i}: outer={:?} inner={:?}", w.outer_position(), w.inner_size());
                }
            }
        });
    });
}

fn open_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); return; }
    let url = "settings.html";
    let loc = i18n::resolve(&app.state::<AppState>().settings.lock().unwrap().ui_lang);
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(url.into()))
        .title(if loc.starts_with("zh") { "Tapslate 设置" } else { "Tapslate Settings" })
        .inner_size(520.0, 700.0).resizable(false).maximizable(false).center().focused(true).build()
        .map(|w| { let _ = w.set_focus(); });
}

fn capture_failed(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") { let _ = w.show(); let _ = w.set_focus(); let _ = w.eval("showCaptureError()"); return; }
    let loc = i18n::resolve(&app.state::<AppState>().settings.lock().unwrap().ui_lang);
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html?capfail=1".into()))
        .title(if loc.starts_with("zh") { "Tapslate 设置" } else { "Tapslate Settings" })
        .inner_size(520.0, 700.0).resizable(false).maximizable(false).center().focused(true).build();
}

// ---------------- commands ----------------

#[tauri::command]
fn overlay_ready(window: tauri::WebviewWindow) {
    let _ = window.show(); let _ = window.set_focus();
}

/// Shrinks the overlay to the result frame: (x, y, w, h) in CSS px relative to the overlay's current origin.
#[tauri::command]
fn set_frame(window: tauri::WebviewWindow, x: f64, y: f64, w: f64, h: f64) -> Result<(), String> {
    let s = window.scale_factor().map_err(|e| e.to_string())?;
    let p = window.outer_position().map_err(|e| e.to_string())?;
    let _ = window.set_size(PhysicalSize::new((w * s).round() as u32, (h * s).round() as u32));
    window.set_position(PhysicalPosition::new(p.x + (x * s).round() as i32, p.y + (y * s).round() as i32)).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn log(msg: String) { eprintln!("[ui] {msg}"); }

#[tauri::command]
fn close_all(app: AppHandle) { close_overlays(&app); }

#[tauri::command]
fn cancel_job(app: AppHandle) { app.state::<AppState>().cancel.lock().unwrap().store(true, Ordering::Relaxed); }

/// Closes the overlays on every display except the one the user is selecting on, and frees their screenshots.
#[tauri::command]
fn focus_display(app: AppHandle, index: usize) {
    for (label, w) in app.webview_windows() { if label.starts_with("overlay") && label != format!("overlay{index}") { let _ = w.destroy(); } }
    let st = app.state::<AppState>();
    let mut shots = st.shots.lock().unwrap();
    for (i, slot) in shots.iter_mut().enumerate() {
        if i != index { *slot = None; }
    }
}

#[tauri::command]
async fn translate(app: AppHandle, index: usize, x: f64, y: f64, w: f64, h: f64, scale: f64) -> Result<TrResult, String> {
    let st = app.state::<AppState>();
    let gen = st.capture_gen.load(Ordering::SeqCst);
    let cancel = Arc::new(AtomicBool::new(false));
    *st.cancel.lock().unwrap() = cancel.clone();
    let job = st.job.fetch_add(1, Ordering::Relaxed) + 1;
    let crop = {
        let shots = st.shots.lock().unwrap();
        let s = shots.get(index).and_then(|s| s.as_ref()).ok_or("no_capture")?;
        let r = Rect::new((x * scale).round() as i32, (y * scale).round() as i32, ((x + w) * scale).round() as i32, ((y + h) * scale).round() as i32);
        tapslate_core::img::crop(&s.img, r)
    };
    let (cfg, target) = { let s = st.settings.lock().unwrap(); (s.llm(), s.target_lang.clone()) };
    if !cfg.is_complete() { return Err("llm_config".into()); }
    let orig_png = png_fast(&crop);
    let ocr = st.ocr.clone();
    let cancel_worker = cancel.clone();
    let t0 = std::time::Instant::now();
    let res = tauri::async_runtime::spawn_blocking(move || tapslate_core::pipeline::translate(&ocr, &crop, &target, &cfg, &*cancel_worker)).await.map_err(|e| e.to_string())?;
    match res {
        Ok(out) => {
            if cancel.load(Ordering::Relaxed) || st.capture_gen.load(Ordering::SeqCst) != gen || !st.open.load(Ordering::SeqCst) {
                return Err("cancelled".into());
            }
            let png = png_fast(&out.image);
            {
                let mut results = st.results.lock().unwrap();
                results.clear();
                results.insert(format!("result/{job}"), png);
                results.insert(format!("orig/{job}"), orig_png);
            }
            // Drop full-resolution frozen screenshots immediately once result is ready.
            {
                let mut shots = st.shots.lock().unwrap();
                shots.clear();
                shots.shrink_to_fit();
            }
            Ok(TrResult { url: format!("result/{job}"), orig: format!("orig/{job}"), items: out.items, ocr_ms: out.ocr_ms, llm_ms: out.llm_ms, total_ms: t0.elapsed().as_millis(), vision: out.vision })
        }
        Err(e) => Err(if e.downcast_ref::<tapslate_core::ocr::Cancelled>().is_some() { "cancelled".into() }
            else if e.downcast_ref::<tapslate_core::pipeline::NoText>().is_some() { "no_text".into() }
            else if let Some(l) = e.downcast_ref::<tapslate_core::llm::LlmError>() { if l.msg == "llm_config" { "llm_config".into() } else { l.msg.clone() } }
            else { e.to_string() }),
    }
}

#[tauri::command]
async fn test_llm(base_url: String, model: String, api_key: String) -> Result<(), String> {
    let cfg = tapslate_core::llm::LlmConfig { base_url, api_key, model };
    tauri::async_runtime::spawn_blocking(move || tapslate_core::llm::test_connection(&cfg))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    use tauri_plugin_clipboard_manager::ClipboardExt;
    app.clipboard().write_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_settings(app: AppHandle) -> serde_json::Value {
    let st = app.state::<AppState>();
    let s = st.settings.lock().unwrap().clone();
    let sc_err = st.shortcut_error.lock().unwrap().clone();
    let langs: Vec<_> = tapslate_core::langs::LANGS.iter().map(|l| serde_json::json!({"code": l.0, "name": l.1})).collect();
    serde_json::json!({ "settings": s, "langs": langs, "locale": i18n::resolve(&s.ui_lang), "locales": i18n::LOCALES, "shortcut_error": sc_err })
}

#[tauri::command]
fn get_locale(app: AppHandle) -> String { i18n::resolve(&app.state::<AppState>().settings.lock().unwrap().ui_lang) }

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    let st = app.state::<AppState>();
    let old = st.settings.lock().unwrap().clone();
    let had_sc_err = st.shortcut_error.lock().unwrap().is_some();
    if settings.shortcut != old.shortcut || had_sc_err {
        let gs = app.global_shortcut();
        let _ = gs.unregister(old.shortcut.as_str());
        if let Err(e) = gs.register(settings.shortcut.as_str()) {
            if !had_sc_err { let _ = gs.register(old.shortcut.as_str()); }
            return Err(format!("shortcut: {e}"));
        }
        *st.shortcut_error.lock().unwrap() = None;
    }
    settings.save(&st.settings_path).map_err(|e| e.to_string())?;
    let relabel = settings.ui_lang != old.ui_lang || settings.shortcut != old.shortcut;
    *st.settings.lock().unwrap() = settings;
    if relabel { let _ = build_tray_menu(&app); }
    Ok(())
}

#[tauri::command]
fn show_settings(app: AppHandle) { close_overlays(&app); open_settings(&app); }

#[tauri::command]
fn restart_app(app: AppHandle) { app.restart(); }

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool { use tauri_plugin_autostart::ManagerExt; app.autolaunch().is_enabled().unwrap_or(false) }

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let m = app.autolaunch();
    (if enabled { m.enable() } else { m.disable() }).map_err(|e| e.to_string())
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    let st = app.state::<AppState>();
    let (loc, sc) = { let s = st.settings.lock().unwrap(); (i18n::resolve(&s.ui_lang), s.shortcut.clone()) };
    let tr = MenuItem::with_id(app, "translate", i18n::t(&loc, "translate"), true, Some(sc.as_str()))?;
    let set = MenuItem::with_id(app, "settings", i18n::t(&loc, "settings"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", i18n::t(&loc, "quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&tr, &PredefinedMenuItem::separator(app)?, &set, &PredefinedMenuItem::separator(app)?, &quit])?;
    if let Some(t) = app.tray_by_id("main") { t.set_menu(Some(menu))?; }
    Ok(())
}

fn models_dir(app: &AppHandle) -> PathBuf {
    let res = app.path().resource_dir().ok().map(|d| d.join("models/ocr"));
    match res { Some(d) if d.join("det.onnx").exists() => d, _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models/ocr") }
}

fn main() {
    tauri::Builder::default()
        // Launching Tapslate again (Start menu, desktop shortcut) focuses the running copy's Settings.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_settings(app)))
        // Optional launch at login (toggle in Settings); a login launch passes --autostart and stays in the tray.
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent /* ignored on Windows: uses the Run registry key */, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _sc, ev| {
            if ev.state == ShortcutState::Pressed { start_capture(app); }
        }).build())
        .register_uri_scheme_protocol("tapslate", |ctx, req| {
            let app = ctx.app_handle();
            let path = req.uri().path().trim_start_matches('/').to_string();
            let st = app.state::<AppState>();
            let body = if let Some(i) = path.strip_prefix("shot/") { i.parse::<usize>().ok().and_then(|i| st.shots.lock().unwrap().get(i).and_then(|s| s.as_ref().map(|s| s.png.clone()))) }
                else { st.results.lock().unwrap().get(&path).cloned() };
            match body {
                Some(b) => tauri::http::Response::builder().header("Content-Type", "image/png").header("Access-Control-Allow-Origin", "*").body(b).unwrap(),
                None => tauri::http::Response::builder().status(404).body(vec![]).unwrap(),
            }
        })
        .invoke_handler(tauri::generate_handler![log, overlay_ready, set_frame, close_all, cancel_job, focus_display, translate, test_llm, copy_text, get_settings, get_locale, save_settings, show_settings, restart_app, get_autostart, set_autostart])
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = Settings::load(&settings_path);
            let ocr = Arc::new(Ocr::new(Models::small(&models_dir(app.handle()))));
            let shortcut = settings.shortcut.clone();
            app.manage(AppState { settings: Mutex::new(settings), settings_path, ocr: ocr.clone(), shots: Mutex::new(vec![]), results: Mutex::new(HashMap::new()),
                cancel: Mutex::new(Arc::new(AtomicBool::new(false))), capture_gen: AtomicU64::new(0), job: AtomicU64::new(0), open: AtomicBool::new(false), shortcut_error: Mutex::new(None) });
            // Fonts load in the background; OCR models load on the shortcut and are dropped after 60 s idle,
            // so the tray app holds only a few MB between translations.
            std::thread::spawn(move || {
                tapslate_core::text::warm();
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    if ocr.unload_if_idle(std::time::Duration::from_secs(60)) {
                        tapslate_core::text::trim_cache();
                        trim_memory();
                        eprintln!("[mem] OCR models unloaded after idle");
                    }
                }
            });
            TrayIconBuilder::with_id("main")
                // The colour app icon (a black glyph vanishes on a dark taskbar).
                .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/64x64.png"))?)
                .tooltip("Tapslate").show_menu_on_left_click(false)
                // Left click opens Settings; the menu stays on right click.
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev { open_settings(tray.app_handle()); }
                })
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "translate" => start_capture(app), "settings" => open_settings(app), "quit" => app.exit(0), _ => {}
                })
                .build(app)?;
            build_tray_menu(app.handle())?;
            if let Err(e) = app.global_shortcut().register(shortcut.as_str()) {
                let msg = format!("{shortcut}: {e}");
                eprintln!("shortcut {msg}");
                *app.state::<AppState>().shortcut_error.lock().unwrap() = Some(msg);
            }
            // Launching the app (Start menu, desktop shortcut) shows Settings; closing it leaves the tray app running.
            // A launch at login (--autostart) stays in the tray.
            if !std::env::args().any(|a| a == "--autostart") { open_settings(app.handle()); }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("tauri app")
        .run(|_app, ev| { if let tauri::RunEvent::ExitRequested { api, code, .. } = ev { if code.is_none() { api.prevent_exit(); } } });
}
