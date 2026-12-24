#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod media;
mod settings;
mod ui;
mod win32;

use media::{MediaItem, MediaKind, collect_media_from_paths, extract_exif, handle_media_protocol};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde::Deserialize;
use settings::PlayerSettings;
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tao::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[derive(Debug, Clone)]
enum UserEvent {
    MainIpc(String),
    FooterIpc(String),
    DropPaths(Vec<PathBuf>),
    SlideshowTick,
    DoCapture { save_to_file: bool },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum IpcMsg {
    Hover { value: bool },
    Drag,
    DragFooter,
    Resize { dir: String },
    Minimize,
    Close,
    OpenFile,
    OpenFolder,
    TogglePlay,
    Prev,
    Next,
    ToggleMute,
    ToggleLoop,
    ToggleExif,
    ToggleCaptureMargin,
    ToggleSlideshow,
    ToggleTopmost,
    CaptureCopy,
    CaptureSave,
    SetTheme { theme: String },
    SetStretch { stretch: String },
    SetLedgeHeight { height: f64 },
    SetVolume { volume: f64 },
    VolumeDelta { delta: f64 },
    Seek { pos: f64 },
    SnapAspect { width: f64, height: f64 },
    OpenMenu,
    MediaDims { specs: String },
    VideoProgress { pos: f64, dur: f64, playing: bool },
    VideoState { playing: bool },
    VideoEnded,
}

struct AppState {
    settings: PlayerSettings,
    playlist: Vec<MediaItem>,
    current_index: Option<usize>,
    is_playing: bool,
    main_hovered: bool,
    footer_hovered: bool,
    slideshow_active: Arc<AtomicBool>,
}

fn get_hwnd(window: &tao::window::Window) -> isize {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::Win32(win32_handle) = handle.as_raw()
    {
        return win32_handle.hwnd.get();
    }
    0
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn main() {
    let settings = PlayerSettings::load();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut main_builder = WindowBuilder::new()
        .with_title("MascotPlayer")
        .with_decorations(false)
        .with_transparent(false)
        .with_resizable(true)
        .with_min_inner_size(LogicalSize::new(320.0, 200.0))
        .with_inner_size(LogicalSize::new(
            settings.width.max(320.0),
            settings.height.max(200.0),
        ))
        .with_always_on_top(settings.always_on_top);

    if let (Some(x), Some(y)) = (settings.x, settings.y)
        && (-2000.0..=6000.0).contains(&x)
        && (-2000.0..=4000.0).contains(&y)
    {
        main_builder = main_builder.with_position(LogicalPosition::new(x, y));
    }

    let main_window = main_builder.build(&event_loop).expect("Failed to create main window");
    let main_pos = main_window.outer_position().unwrap_or(PhysicalPosition::new(100, 100));
    let main_size = main_window.outer_size();
    let scale = main_window.scale_factor();

    let footer_h_phys = (settings.ledge_height * scale).round() as i32;
    let footer_window = WindowBuilder::new()
        .with_title("MascotPlayer ExifFooter")
        .with_decorations(false)
        .with_transparent(false)
        .with_resizable(true)
        .with_inner_size(PhysicalSize::new(main_size.width, footer_h_phys as u32))
        .with_position(PhysicalPosition::new(main_pos.x, main_pos.y + main_size.height as i32))
        .with_always_on_top(settings.always_on_top)
        .build(&event_loop)
        .expect("Failed to create footer window");

    let main_hwnd = get_hwnd(&main_window);
    let footer_hwnd = get_hwnd(&footer_window);

    win32::configure_window_for_desktop_mate(main_hwnd);
    win32::configure_window_for_desktop_mate(footer_hwnd);
    win32::link_footer_to_main(main_hwnd, footer_hwnd, footer_h_phys);

    let proxy_main_ipc = proxy.clone();
    let proxy_main_drop = proxy.clone();
    let main_webview = WebViewBuilder::new()
        .with_custom_protocol("mascot".into(), |_id, request| handle_media_protocol(&request))
        .with_html(ui::MAIN_HTML)
        .with_ipc_handler(move |req| {
            let _ = proxy_main_ipc.send_event(UserEvent::MainIpc(req.body().to_string()));
        })
        .with_drag_drop_handler(move |event| {
            if let wry::DragDropEvent::Drop { paths, .. } = event {
                let _ = proxy_main_drop.send_event(UserEvent::DropPaths(paths));
            }
            true
        })
        .build(&main_window)
        .expect("Failed to create main webview");

    let proxy_footer_ipc = proxy.clone();
    let proxy_footer_drop = proxy.clone();
    let footer_webview = WebViewBuilder::new()
        .with_html(ui::FOOTER_HTML)
        .with_ipc_handler(move |req| {
            let _ = proxy_footer_ipc.send_event(UserEvent::FooterIpc(req.body().to_string()));
        })
        .with_drag_drop_handler(move |event| {
            if let wry::DragDropEvent::Drop { paths, .. } = event {
                let _ = proxy_footer_drop.send_event(UserEvent::DropPaths(paths));
            }
            true
        })
        .build(&footer_window)
        .expect("Failed to create footer webview");

    let slideshow_active = Arc::new(AtomicBool::new(false));
    let slideshow_flag = slideshow_active.clone();
    let slideshow_proxy = proxy.clone();
    let slideshow_secs = settings.slideshow_seconds.clamp(2, 120);
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(slideshow_secs));
            if slideshow_flag.load(Ordering::Relaxed) {
                let _ = slideshow_proxy.send_event(UserEvent::SlideshowTick);
            }
        }
    });

    let cli_path = std::env::args().nth(1).map(PathBuf::from).filter(|p| p.exists());
    let initial_path = cli_path.or_else(|| {
        settings
            .last_file
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.exists())
    });

    let mut state = AppState {
        settings,
        playlist: Vec::new(),
        current_index: None,
        is_playing: false,
        main_hovered: false,
        footer_hovered: false,
        slideshow_active,
    };

    apply_settings_to_ui(&state.settings, &main_webview, &footer_webview);
    if let Some(path) = initial_path {
        load_paths(&[path], &mut state, &main_webview, &footer_webview);
    } else {
        update_footer_state(&state, &footer_webview);
    }

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_bounds_and_exit(&main_window, &mut state, control_flow);
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::DropPaths(paths) => {
                    load_paths(&paths, &mut state, &main_webview, &footer_webview);
                }
                UserEvent::SlideshowTick => {
                    if let Some(idx) = state.current_index
                        && let Some(item) = state.playlist.get(idx)
                        && item.kind == MediaKind::Image
                        && state.playlist.len() > 1
                    {
                        let next = (idx + 1) % state.playlist.len();
                        play_index(next, &mut state, &main_webview, &footer_webview);
                    }
                }
                UserEvent::MainIpc(body) => {
                    handle_ipc(
                        &body,
                        false,
                        &main_window,
                        &footer_window,
                        main_hwnd,
                        &main_webview,
                        &footer_webview,
                        &proxy,
                        &mut state,
                        control_flow,
                    );
                }
                UserEvent::FooterIpc(body) => {
                    handle_ipc(
                        &body,
                        true,
                        &main_window,
                        &footer_window,
                        main_hwnd,
                        &main_webview,
                        &footer_webview,
                        &proxy,
                        &mut state,
                        control_flow,
                    );
                }
                UserEvent::DoCapture { save_to_file } => {
                    let sc = main_window.scale_factor();
                    let (px, pt, pb) = if state.settings.capture_with_margin {
                        ((24.0 * sc).round() as i32, (24.0 * sc).round() as i32, (140.0 * sc).round() as i32)
                    } else {
                        (0, 0, 0)
                    };
                    let captured = win32::get_capture_rect(main_hwnd, px, pt, pb)
                        .and_then(capture::capture_screen_bgra);

                    let _ = main_webview.evaluate_script("window.__setCaptureMode(false);");
                    let _ = footer_webview.evaluate_script("window.__setCaptureMode(false);");

                    if let Some((w, h, bgra)) = captured {
                        if save_to_file {
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("スクリーンショットを保存")
                                .set_file_name("MascotPlayer_capture.png")
                                .add_filter("PNG画像", &["png"])
                                .save_file()
                            {
                                match capture::save_bgra_as_png(&path, w, h, &bgra) {
                                    Ok(()) => {
                                        let _ = main_webview.evaluate_script(
                                            "window.__showToast('💾 PNGを保存しました');",
                                        );
                                    }
                                    Err(_) => {
                                        let _ = main_webview.evaluate_script(
                                            "window.__showToast('⚠️ 保存に失敗しました');",
                                        );
                                    }
                                }
                            }
                        } else if capture::copy_bgra_to_clipboard(w, h, &bgra) {
                            let _ = main_webview.evaluate_script(
                                "window.__showToast('📋 クリップボードにコピーしました (Ctrl+Vで共有)');",
                            );
                        }
                    }
                }
            },
            _ => {}
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn handle_ipc(
    body: &str,
    from_footer: bool,
    main_window: &tao::window::Window,
    footer_window: &tao::window::Window,
    main_hwnd: isize,
    main_webview: &wry::WebView,
    footer_webview: &wry::WebView,
    proxy: &tao::event_loop::EventLoopProxy<UserEvent>,
    state: &mut AppState,
    control_flow: &mut ControlFlow,
) {
    let Ok(msg) = serde_json::from_str::<IpcMsg>(body) else {
        return;
    };

    match msg {
        IpcMsg::Hover { value } => {
            if from_footer {
                state.footer_hovered = value;
            } else {
                state.main_hovered = value;
            }
            let show = state.main_hovered || state.footer_hovered;
            let js = format!("window.__setHover({show});");
            let _ = main_webview.evaluate_script(&js);
            let _ = footer_webview.evaluate_script(&js);
        }
        IpcMsg::Drag | IpcMsg::DragFooter => win32::start_window_drag(main_hwnd),
        IpcMsg::Resize { dir } => win32::start_window_resize(main_hwnd, &dir),
        IpcMsg::Minimize => main_window.set_minimized(true),
        IpcMsg::Close => save_bounds_and_exit(main_window, state, control_flow),
        IpcMsg::OpenFile => {
            if let Some(files) = rfd::FileDialog::new()
                .set_title("画像・動画を開く")
                .add_filter(
                    "メディアファイル",
                    &[
                        "png", "jpg", "jpeg", "bmp", "webp", "avif", "gif", "svg", "mp4", "webm",
                        "mov", "m4v", "mkv", "avi", "wmv",
                    ],
                )
                .pick_files()
                && !files.is_empty()
            {
                load_paths(&files, state, main_webview, footer_webview);
            }
        }
        IpcMsg::OpenFolder => {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("メディアフォルダを開く")
                .pick_folder()
            {
                load_paths(&[folder], state, main_webview, footer_webview);
            }
        }
        IpcMsg::TogglePlay => {
            if let Some(idx) = state.current_index
                && let Some(item) = state.playlist.get(idx)
            {
                if item.kind == MediaKind::Video {
                    let _ = main_webview.evaluate_script("window.__toggleVideoPlay();");
                } else {
                    state.settings.slideshow = !state.settings.slideshow;
                    state.is_playing = state.settings.slideshow;
                    state
                        .slideshow_active
                        .store(state.settings.slideshow, Ordering::Relaxed);
                    apply_settings_to_ui(&state.settings, main_webview, footer_webview);
                    update_footer_state(state, footer_webview);
                }
            }
        }
        IpcMsg::Prev => {
            if !state.playlist.is_empty() {
                let cur = state.current_index.unwrap_or(0);
                let prev = (cur + state.playlist.len() - 1) % state.playlist.len();
                play_index(prev, state, main_webview, footer_webview);
            }
        }
        IpcMsg::Next => {
            if !state.playlist.is_empty() {
                let cur = state.current_index.unwrap_or(0);
                let next = (cur + 1) % state.playlist.len();
                play_index(next, state, main_webview, footer_webview);
            }
        }
        IpcMsg::ToggleMute => {
            state.settings.muted = !state.settings.muted;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
            update_footer_state(state, footer_webview);
        }
        IpcMsg::ToggleLoop => {
            state.settings.loop_media = !state.settings.loop_media;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
            update_footer_state(state, footer_webview);
        }
        IpcMsg::ToggleExif => {
            state.settings.show_exif = !state.settings.show_exif;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::ToggleCaptureMargin => {
            state.settings.capture_with_margin = !state.settings.capture_with_margin;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::CaptureCopy | IpcMsg::CaptureSave => {
            let save_to_file = matches!(msg, IpcMsg::CaptureSave);
            let _ = main_webview.evaluate_script("window.__setCaptureMode(true);");
            let _ = footer_webview.evaluate_script("window.__setCaptureMode(true);");
            let p = proxy.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(75));
                let _ = p.send_event(UserEvent::DoCapture { save_to_file });
            });
        }
        IpcMsg::ToggleSlideshow => {
            state.settings.slideshow = !state.settings.slideshow;
            state
                .slideshow_active
                .store(state.settings.slideshow, Ordering::Relaxed);
            if let Some(idx) = state.current_index
                && state.playlist.get(idx).is_some_and(|i| i.kind == MediaKind::Image)
            {
                state.is_playing = state.settings.slideshow;
            }
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
            update_footer_state(state, footer_webview);
        }
        IpcMsg::ToggleTopmost => {
            state.settings.always_on_top = !state.settings.always_on_top;
            main_window.set_always_on_top(state.settings.always_on_top);
            footer_window.set_always_on_top(state.settings.always_on_top);
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::SetTheme { theme } => {
            state.settings.theme = theme;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::SetStretch { stretch } => {
            state.settings.stretch = stretch;
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::SetLedgeHeight { height } => {
            state.settings.ledge_height = height.clamp(36.0, 140.0);
            let px = (state.settings.ledge_height * main_window.scale_factor()).round() as i32;
            win32::update_footer_height(main_hwnd, px);
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
        }
        IpcMsg::SetVolume { volume } => {
            state.settings.volume = volume.clamp(0.0, 1.0);
            if state.settings.volume > 0.0 && state.settings.muted {
                state.settings.muted = false;
            }
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
            update_footer_state(state, footer_webview);
        }
        IpcMsg::VolumeDelta { delta } => {
            state.settings.volume = (state.settings.volume + delta).clamp(0.0, 1.0);
            if state.settings.volume > 0.0 && state.settings.muted {
                state.settings.muted = false;
            }
            apply_settings_to_ui(&state.settings, main_webview, footer_webview);
            update_footer_state(state, footer_webview);
        }
        IpcMsg::Seek { pos } => {
            let _ = main_webview.evaluate_script(&format!("window.__seekVideo({pos});"));
        }
        IpcMsg::SnapAspect { width, height } => {
            if width > 0.0 && height > 0.0 {
                let sc = main_window.scale_factor();
                let cur = main_window.inner_size().to_logical::<f64>(sc);
                let is_fill =
                    state.settings.stretch == "fill" || state.settings.theme == "minimal";
                let pad_x = if is_fill { 2.0 } else { 50.0 };
                let pad_top = if is_fill { 1.0 } else { 21.0 };
                let content_w = (cur.width - pad_x).max(200.0);
                let target_h =
                    (content_w * (height / width) + pad_top).clamp(200.0, 1000.0);
                main_window.set_inner_size(LogicalSize::new(cur.width, target_h));
            }
        }
        IpcMsg::OpenMenu => {
            let _ = main_webview.evaluate_script("window.__openMenuFromFooter();");
        }
        IpcMsg::MediaDims { specs } => {
            if let Ok(specs_j) = serde_json::to_string(&specs) {
                let _ = footer_webview.evaluate_script(&format!("window.__setSpecs({specs_j});"));
            }
        }
        IpcMsg::VideoProgress { pos, dur, playing } => {
            state.is_playing = playing;
            let _ = footer_webview
                .evaluate_script(&format!("window.__updateProgress({pos}, {dur});"));
        }
        IpcMsg::VideoState { playing } => {
            state.is_playing = playing;
            update_footer_state(state, footer_webview);
        }
        IpcMsg::VideoEnded => {
            if !state.settings.loop_media && state.playlist.len() > 1 {
                let cur = state.current_index.unwrap_or(0);
                let next = (cur + 1) % state.playlist.len();
                play_index(next, state, main_webview, footer_webview);
            } else {
                state.is_playing = false;
                update_footer_state(state, footer_webview);
            }
        }
    }
}

fn save_bounds_and_exit(
    main_window: &tao::window::Window,
    state: &mut AppState,
    control_flow: &mut ControlFlow,
) {
    let sc = main_window.scale_factor();
    let pos = main_window.outer_position().unwrap_or_default().to_logical::<f64>(sc);
    let size = main_window.inner_size().to_logical::<f64>(sc);
    state.settings.x = Some(pos.x);
    state.settings.y = Some(pos.y);
    state.settings.width = size.width;
    state.settings.height = size.height;
    state.settings.save();
    *control_flow = ControlFlow::Exit;
}

fn apply_settings_to_ui(
    settings: &PlayerSettings,
    main_webview: &wry::WebView,
    footer_webview: &wry::WebView,
) {
    if let Ok(json) = serde_json::to_string(settings) {
        let _ = main_webview.evaluate_script(&format!("window.__applySettings({json});"));
    }
    if let Ok(theme_json) = serde_json::to_string(&settings.theme) {
        let _ = footer_webview.evaluate_script(&format!(
            "window.__applyTheme({theme_json}, {});",
            settings.show_exif
        ));
    }
}

fn load_paths(
    paths: &[PathBuf],
    state: &mut AppState,
    main_webview: &wry::WebView,
    footer_webview: &wry::WebView,
) {
    let (items, start_idx) = collect_media_from_paths(paths);
    if items.is_empty() {
        return;
    }
    state.playlist = items;
    play_index(start_idx, state, main_webview, footer_webview);
}

fn play_index(
    index: usize,
    state: &mut AppState,
    main_webview: &wry::WebView,
    footer_webview: &wry::WebView,
) {
    let Some(item) = state.playlist.get(index).cloned() else {
        return;
    };
    state.current_index = Some(index);
    state.settings.last_file = Some(item.path.clone());

    let encoded = percent_encode(&item.path);
    let url = format!("http://mascot.localhost/media?path={encoded}");
    let kind_str = match item.kind {
        MediaKind::Image => "image",
        MediaKind::Video => "video",
    };

    state.is_playing = match item.kind {
        MediaKind::Video => true,
        MediaKind::Image => state.settings.slideshow,
    };
    state.slideshow_active.store(
        item.kind == MediaKind::Image && state.settings.slideshow,
        Ordering::Relaxed,
    );

    let exif = if item.kind == MediaKind::Image {
        extract_exif(&item.path)
    } else {
        Default::default()
    };
    let has_exif_specs = !exif.specs.is_empty();

    if let (Ok(url_j), Ok(kind_j)) = (serde_json::to_string(&url), serde_json::to_string(kind_str)) {
        let _ = main_webview.evaluate_script(&format!(
            "window.__loadMedia({url_j}, {kind_j}, {has_exif_specs});"
        ));
    }
    if let (Ok(exif_j), Ok(name_j)) = (serde_json::to_string(&exif), serde_json::to_string(&item.name)) {
        let _ = footer_webview.evaluate_script(&format!(
            "window.__setExif({exif_j}, {name_j}, {});",
            item.kind == MediaKind::Video
        ));
    }
    if item.kind == MediaKind::Image {
        let _ = footer_webview.evaluate_script("window.__updateProgress(0, 0);");
    }
    update_footer_state(state, footer_webview);
}

fn update_footer_state(state: &AppState, footer_webview: &wry::WebView) {
    let (status, is_video) = if let Some(idx) = state.current_index
        && let Some(item) = state.playlist.get(idx)
    {
        let counter = if state.playlist.len() > 1 {
            format!(" ({}/{})", idx + 1, state.playlist.len())
        } else {
            String::new()
        };
        (format!("{}{}", item.name, counter), item.kind == MediaKind::Video)
    } else {
        ("画像・動画をドロップして再生".to_string(), false)
    };

    let payload = serde_json::json!({
        "status": status,
        "is_video": is_video,
        "is_playing": state.is_playing,
        "loop_media": state.settings.loop_media,
        "volume": state.settings.volume,
        "muted": state.settings.muted,
    });
    let _ = footer_webview.evaluate_script(&format!("window.__updateState({payload});"));
}
