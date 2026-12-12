use crate::game_monitor::RootWake;
use std::sync::mpsc::{self, Receiver};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy)]
pub enum Command {
    Show,
    Toggle,
    Widgets,
    Clicks,
    Farm,
    Quick,
    Sync,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    events: Receiver<Command>,
}

impl Tray {
    pub fn new(wake: RootWake) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let menu = Menu::new();
        for (id, text) in [
            ("toggle", "Открыть / скрыть NEXORA"),
            ("widgets", "Показать / скрыть виджеты"),
            ("clicks", "Включить щелчки виджетов"),
            ("farm", "Начать / завершить сессию…"),
            ("quick", "Быстрое меню"),
            ("sync", "Синхронизировать"),
            ("quit", "Выход"),
        ] {
            menu.append(&MenuItem::with_id(id, text, true, None))?;
        }
        let icon = Icon::from_rgba(include_bytes!("../packaging/nexora.rgba").to_vec(), 48, 48)?;
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("NEXORA")
            .with_icon(icon)
            .build()?;
        let (send, events) = mpsc::channel();
        let menu_send = send.clone();
        let menu_context = wake.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let command = match event.id.0.as_str() {
                "toggle" => Command::Toggle,
                "widgets" => Command::Widgets,
                "clicks" => Command::Clicks,
                "farm" => Command::Farm,
                "quick" => Command::Quick,
                "sync" => Command::Sync,
                "quit" => Command::Quit,
                _ => return,
            };
            let _ = menu_send.send(command);
            menu_context.request();
        }));
        let icon_context = wake;
        TrayIconEvent::set_event_handler(Some(move |event| {
            if matches!(
                event,
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                let _ = send.send(Command::Show);
                icon_context.request();
            }
        }));
        Ok(Self {
            _icon: icon,
            events,
        })
    }

    pub fn drain(&self) -> Vec<Command> {
        self.events.try_iter().collect()
    }
}
