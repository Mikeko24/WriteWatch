use eframe::egui::Context;
use std::sync::mpsc::{Receiver, sync_channel};
use tray_icon::{menu::*, *};
#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Toggle,
    History,
    Settings,
    Exit,
}
pub struct Tray {
    _icon: TrayIcon,
    toggle: MenuItem,
    pub events: Receiver<Action>,
}
impl Tray {
    pub fn new(ctx: Context) -> crate::error::Result<Self> {
        let menu = Menu::new();
        let mut actions = Vec::new();
        let toggle = MenuItem::new("Start monitoring", true, None);
        for (label, action) in [
            ("Open WriteWatch", Action::Open),
            ("Start monitoring", Action::Toggle),
            ("Open History", Action::History),
            ("Open Settings", Action::Settings),
            ("Exit", Action::Exit),
        ] {
            let item = if matches!(action, Action::Toggle) {
                toggle.clone()
            } else {
                MenuItem::new(label, true, None)
            };
            menu.append(&item)?;
            actions.push((item.id().clone(), action));
        }
        let data = crate::icon();
        let icon = TrayIconBuilder::new()
            .with_guid(super::notifications::tray_id())
            .with_icon(tray_icon::Icon::from_rgba(
                data.rgba,
                data.width,
                data.height,
            )?)
            .with_menu(Box::new(menu))
            .with_tooltip("WriteWatch")
            .build()?;
        let (tx, events) = sync_channel(16);
        let menu_tx = tx.clone();
        let repaint = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Some((_, action)) = actions.iter().find(|v| v.0 == e.id) {
                let _ = menu_tx.try_send(*action);
                repaint.request_repaint()
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if matches!(e, TrayIconEvent::DoubleClick { .. }) {
                let _ = tx.try_send(Action::Open);
                ctx.request_repaint()
            }
        }));
        Ok(Self {
            _icon: icon,
            toggle,
            events,
        })
    }
    pub fn status(&self, running: bool) {
        self.toggle.set_text(if running {
            "Pause monitoring"
        } else {
            "Start monitoring"
        })
    }
}
pub fn single_instance() -> bool {
    use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};
    unsafe {
        // Retain this handle for the process lifetime, including when the window is hidden.
        let handle = CreateMutexW(
            std::ptr::null(),
            0,
            super::wide(r"Local\WriteWatchRust.UI.v1").as_ptr(),
        );
        if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let window = FindWindowW(std::ptr::null(), super::wide("WriteWatch").as_ptr());
            if !window.is_null() {
                ShowWindowAsync(window, SW_RESTORE);
                SetForegroundWindow(window);
            }
            return false;
        }
        true
    }
}
