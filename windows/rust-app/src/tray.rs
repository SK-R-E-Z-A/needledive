use eframe::egui;
use std::sync::mpsc;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};

pub enum Command {
    Show,
    Compact,
    Background,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    pub events: mpsc::Receiver<Command>,
}

impl Tray {
    pub fn new(ctx: egui::Context) -> Result<Self, String> {
        let menu = Menu::new();
        let show = MenuItem::new("Show full window", true, None);
        let compact = MenuItem::new("Show floating orb", true, None);
        let background = MenuItem::new("Hide to background (tray only)", true, None);
        let quit = MenuItem::new("Quit NeedleDive", true, None);
        menu.append_items(&[&show, &compact, &background, &quit])
            .map_err(|e| e.to_string())?;
        let img = image::load_from_memory(include_bytes!("../assets/logo.png"))
            .map_err(|e| e.to_string())?
            .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        let icon = Icon::from_rgba(img.into_raw(), 32, 32).map_err(|e| e.to_string())?;
        let icon = TrayIconBuilder::new()
            .with_tooltip("NeedleDive")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            // Left-click returns to the full window; the menu opens on right-click.
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;
        let (tx, events) = mpsc::channel();
        let (show, compact, background, quit) = (
            show.id().clone(),
            compact.id().clone(),
            background.id().clone(),
            quit.id().clone(),
        );
        let menu_tx = tx.clone();
        let menu_ctx = ctx.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let command = if event.id == show {
                Some(Command::Show)
            } else if event.id == compact {
                Some(Command::Compact)
            } else if event.id == background {
                Some(Command::Background)
            } else if event.id == quit {
                Some(Command::Quit)
            } else {
                None
            };
            if let Some(command) = command {
                let _ = menu_tx.send(command);
                menu_ctx.request_repaint();
            }
        }));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let _ = tx.send(Command::Show);
                ctx.request_repaint();
            }
        }));
        Ok(Self {
            _icon: icon,
            events,
        })
    }
}
