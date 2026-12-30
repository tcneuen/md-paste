//! Operating-system calls: sending the paste keystroke, alerts, single instance.

#[cfg(windows)]
mod imp {
    use std::{mem, ptr, thread, time::Duration};
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::{Diagnostics::Debug::MessageBeep, Threading::CreateMutexW},
        UI::{
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
                KEYEVENTF_KEYUP, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
            },
            WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK},
        },
    };

    use windows::{
        core::{h, Result as WinResult, HSTRING},
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
    };

    const APP_ID: &str = "md-paste";

    /// Shows a silent notification that replaces the previous one.
    pub fn notify(message: &str) -> WinResult<()> {
        // Windows only shows notifications from apps it has a name for.
        windows_registry::CURRENT_USER
            .create(format!("SOFTWARE\\Classes\\AppUserModelId\\{APP_ID}"))?
            .set_string("DisplayName", "md-paste")?;
        let message = message.replace('&', "&amp;").replace('<', "&lt;");
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(format!(
            "<toast><visual><binding template=\"ToastGeneric\"><text>{message}</text>\
             </binding></visual><audio silent=\"true\"/></toast>"
        )))?;
        let toast = ToastNotification::CreateToastNotification(&xml)?;
        toast.SetTag(h!("status"))?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
    }

    #[test]
    fn notification_is_accepted_by_windows() {
        notify("Pasted <as> rich & text").unwrap();
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn modifiers_held() -> bool {
        [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&k| unsafe { GetAsyncKeyState(k as i32) } < 0)
    }

    fn key(vk: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    /// Sends Ctrl+V to the focused window once the hotkey's own keys are up;
    /// otherwise the target would see Ctrl+Alt+V.
    pub fn paste() -> Result<(), String> {
        let mut waited = 0;
        while modifiers_held() {
            if waited >= 2000 {
                return Err("Shortcut keys still held. Press Ctrl+V to paste".to_string());
            }
            thread::sleep(Duration::from_millis(10));
            waited += 10;
        }
        let inputs = [
            key(VK_CONTROL, 0),
            key(VK_V, 0),
            key(VK_V, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        let sent = unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                mem::size_of::<INPUT>() as i32,
            )
        };
        if sent as usize == inputs.len() {
            Ok(())
        } else {
            Err("Windows blocked the paste. Press Ctrl+V to paste".to_string())
        }
    }

    pub fn alert(message: &str) {
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                wide(message).as_ptr(),
                wide("md-paste").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
        }
    }

    pub fn beep() {
        unsafe { MessageBeep(MB_ICONWARNING) };
    }

    /// The mutex is deliberately never closed: it lives as long as the process.
    pub fn is_first_instance() -> bool {
        unsafe {
            CreateMutexW(ptr::null(), 0, wide("md-paste-single-instance").as_ptr());
            GetLastError() != ERROR_ALREADY_EXISTS
        }
    }

    pub fn open(path: &std::path::Path) -> std::io::Result<()> {
        std::process::Command::new("notepad.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn paste() -> Result<(), String> {
        Err("Converted. Press paste to insert it".to_string())
    }

    pub fn notify(_: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn alert(message: &str) {
        eprintln!("md-paste: {message}");
    }

    pub fn beep() {}

    pub fn is_first_instance() -> bool {
        true
    }

    pub fn open(path: &std::path::Path) -> std::io::Result<()> {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener)
            .arg(path)
            .spawn()
            .map(|_| ())
    }
}

pub use imp::*;
