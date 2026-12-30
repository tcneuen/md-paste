#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod clipboard;
mod config;
mod icon;
mod platform;
#[cfg(windows)]
mod preview;
mod render;

use arboard::Clipboard;
use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use clipboard::Outcome;
use config::Config;
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::Arc;
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    TrayIcon, TrayIconBuilder,
};
#[cfg(windows)]
use winit::event_loop::EventLoopProxy;
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::WindowId,
};

enum UserEvent {
    Hotkey,
    Menu(MenuEvent),
    #[cfg(windows)]
    PreviewInput(String),
}

struct Tray {
    icon: TrayIcon,
    convert: MenuItem,
    #[cfg(windows)]
    preview: MenuItem,
    startup: CheckMenuItem,
    notifications: CheckMenuItem,
    settings: MenuItem,
    quit: MenuItem,
}

struct App {
    #[cfg(windows)]
    proxy: EventLoopProxy<UserEvent>,
    #[cfg(windows)]
    preview: Option<preview::Preview>,
    config: Config,
    clipboard: Option<Clipboard>,
    auto_launch: Option<AutoLaunch>,
    tray: Option<Tray>,
    // Dropping the manager unregisters the shortcut.
    hotkeys: Option<GlobalHotKeyManager>,
}

impl App {
    fn create_tray(&self) -> Result<Tray, Box<dyn std::error::Error>> {
        let convert = MenuItem::new("Convert clipboard (then press Ctrl+V)", true, None);
        #[cfg(windows)]
        let preview = MenuItem::new("Preview…", true, None);
        let enabled = self
            .auto_launch
            .as_ref()
            .is_some_and(|a| a.is_enabled().unwrap_or(false));
        let startup =
            CheckMenuItem::new("Start at login", self.auto_launch.is_some(), enabled, None);
        let notifications =
            CheckMenuItem::new("Show notifications", true, self.config.notifications, None);
        let settings = MenuItem::new("Settings…", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let menu = Menu::with_items(&[
            &convert,
            #[cfg(windows)]
            &preview,
            &PredefinedMenuItem::separator(),
            &startup,
            &notifications,
            &settings,
            &PredefinedMenuItem::separator(),
            &quit,
        ])?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(format!(
                "md-paste: {} to paste as rich text",
                self.config.hotkey
            ))
            .with_icon(icon::tray_icon())
            .build()?;
        Ok(Tray {
            icon,
            convert,
            #[cfg(windows)]
            preview,
            startup,
            notifications,
            settings,
            quit,
        })
    }

    fn register_hotkey(&mut self) -> Result<(), String> {
        let name = &self.config.hotkey;
        let hotkey: HotKey = name
            .parse()
            .map_err(|_| format!("\"{name}\" is not a valid shortcut."))?;
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        manager
            .register(hotkey)
            .map_err(|_| format!("{name} is already used by another app."))?;
        self.hotkeys = Some(manager);
        Ok(())
    }

    fn run(&mut self, paste: bool) {
        if self.clipboard.is_none() {
            self.clipboard = Clipboard::new().ok();
        }
        let result = match self.clipboard.as_mut() {
            Some(c) => clipboard::convert(c),
            None => Err("The clipboard is not available".to_string()),
        }
        .and_then(|outcome| {
            if paste {
                platform::paste()?;
            }
            Ok(outcome)
        });

        let status = match &result {
            Ok(Outcome::Converted) if paste => "Converted and pasted as rich text",
            Ok(Outcome::AlreadyRich) if paste => "Pasted. It was already rich text",
            Ok(_) => "Ready. Press Ctrl+V to paste",
            Err(message) => {
                platform::beep();
                message
            }
        };
        if let Some(tray) = &self.tray {
            let _ = tray.icon.set_tooltip(Some(format!("md-paste: {status}")));
        }
        if self.config.notifications {
            // Best effort: the tooltip already carries the same status.
            let _ = platform::notify(status);
        }
    }

    #[cfg(windows)]
    fn open_preview(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(preview) = &self.preview {
            return preview.bring_to_front();
        }
        let proxy = self.proxy.clone();
        match preview::Preview::open(event_loop, move |markdown| {
            let _ = proxy.send_event(UserEvent::PreviewInput(markdown));
        }) {
            Ok(preview) => self.preview = Some(preview),
            Err(e) => platform::alert(&format!(
                "Could not open the preview: {e}\n\nIt needs the Microsoft Edge WebView2 Runtime."
            )),
        }
    }

    fn toggle_notifications(&mut self) {
        self.config.notifications = !self.config.notifications;
        if let Some(tray) = &self.tray {
            tray.notifications.set_checked(self.config.notifications);
        }
        if let Err(e) = config::save_notifications(self.config.notifications) {
            platform::alert(&format!("Could not save the notification setting: {e}"));
        }
    }

    fn toggle_startup(&self) {
        let (Some(auto), Some(tray)) = (&self.auto_launch, &self.tray) else {
            return;
        };
        let result = if auto.is_enabled().unwrap_or(false) {
            auto.disable()
        } else {
            auto.enable()
        };
        if let Err(e) = result {
            platform::alert(&format!("Could not change the startup setting: {e}"));
        }
        tray.startup.set_checked(auto.is_enabled().unwrap_or(false));
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause != StartCause::Init {
            return;
        }
        match self.create_tray() {
            Ok(tray) => self.tray = Some(tray),
            Err(e) => {
                platform::alert(&format!("Could not create the tray icon: {e}"));
                event_loop.exit();
                return;
            }
        }
        if let Err(e) = self.register_hotkey() {
            platform::alert(&format!(
                "{e}\n\nThe shortcut is off. Right-click the md-paste tray icon and choose \
                 Settings to pick another one, then restart md-paste."
            ));
        }
    }

    fn resumed(&mut self, _: &ActiveEventLoop) {}

    #[cfg(not(windows))]
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

    #[cfg(windows)]
    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(preview) = self.preview.as_ref().filter(|p| p.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.preview = None,
            WindowEvent::Focused(true) => preview.focus(),
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let event = match event {
            UserEvent::Hotkey => return self.run(self.config.auto_paste),
            UserEvent::Menu(event) => event,
            #[cfg(windows)]
            UserEvent::PreviewInput(markdown) => {
                if let Some(preview) = &self.preview {
                    preview.show(&markdown);
                }
                return;
            }
        };
        let Some(tray) = &self.tray else { return };
        #[cfg(windows)]
        if event.id == *tray.preview.id() {
            return self.open_preview(event_loop);
        }
        if event.id == *tray.convert.id() {
            // The menu took focus from the target window, so only convert.
            self.run(false);
        } else if event.id == *tray.startup.id() {
            self.toggle_startup();
        } else if event.id == *tray.notifications.id() {
            self.toggle_notifications();
        } else if event.id == *tray.settings.id() {
            if let Some(path) = config::path() {
                if let Err(e) = platform::open(&path) {
                    platform::alert(&format!("Could not open {}: {e}", path.display()));
                }
            }
        } else if event.id == *tray.quit.id() {
            event_loop.exit();
        }
    }
}

fn auto_launch() -> Option<AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    AutoLaunchBuilder::new()
        .set_app_name("md-paste")
        .set_app_path(exe.to_str()?)
        .build()
        .ok()
}

fn main() {
    if !platform::is_first_instance() {
        return;
    }
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }
    let event_loop = match builder.build() {
        Ok(event_loop) => event_loop,
        Err(e) => return platform::alert(&format!("Could not start: {e}")),
    };
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy = event_loop.create_proxy();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed {
            let _ = proxy.send_event(UserEvent::Hotkey);
        }
    }));
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let _ = proxy.send_event(UserEvent::Menu(event));
    })));

    let mut app = App {
        #[cfg(windows)]
        proxy: event_loop.create_proxy(),
        #[cfg(windows)]
        preview: None,
        config: config::load(),
        clipboard: None,
        auto_launch: auto_launch(),
        tray: None,
        hotkeys: None,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        platform::alert(&format!("Stopped unexpectedly: {e}"));
    }
}
