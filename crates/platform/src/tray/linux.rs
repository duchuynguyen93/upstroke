//! StatusNotifierItem tray (KDE, and GNOME with the AppIndicator extension), over D-Bus.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{MenuItem, OfflineReason, ToolTip};

use super::{TrayError, TrayEvent, TrayLabels};
use crate::linuxlogic;

/// What the tray service thread owns.
struct Item {
    icon: ksni::Icon,
    labels: TrayLabels,
    enabled: bool,
    presets: Vec<(String, String)>,
    selected: String,
    events: Sender<TrayEvent>,
    online: Arc<AtomicBool>,
}

impl Item {
    fn send(&self, event: TrayEvent) {
        if self.events.send(event).is_err() {
            log::debug!("the app is closing");
        }
    }

    fn entry(label: &str, event: TrayEvent) -> MenuItem<Self> {
        StandardItem {
            label: plain(label),
            activate: Box::new(move |item: &mut Self| item.send(event.clone())),
            ..Default::default()
        }
        .into()
    }
}

/// A single `_` in a menu label marks a shortcut letter.
fn plain(label: &str) -> String {
    label.replace('_', "__")
}

impl ksni::Tray for Item {
    fn id(&self) -> String {
        "com.akitostudio.upstroke".into()
    }

    fn title(&self) -> String {
        "Upstroke".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: self.labels.tooltip.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(TrayEvent::Open);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let sounds = RadioGroup {
            selected: self
                .presets
                .iter()
                .position(|(id, _)| *id == self.selected)
                .unwrap_or(usize::MAX),
            select: Box::new(|item: &mut Self, i| {
                if let Some((id, _)) = item.presets.get(i) {
                    item.selected.clone_from(id);
                    item.send(TrayEvent::Sound(id.clone()));
                }
            }),
            options: self
                .presets
                .iter()
                .map(|(_, name)| RadioItem {
                    label: plain(name),
                    ..Default::default()
                })
                .collect(),
        };
        vec![
            CheckmarkItem {
                label: plain(&self.labels.enabled),
                checked: self.enabled,
                activate: Box::new(|item: &mut Self| item.send(TrayEvent::ToggleEnabled)),
                ..Default::default()
            }
            .into(),
            SubMenu {
                label: plain(&self.labels.sounds),
                submenu: vec![sounds.into()],
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            Self::entry(&self.labels.open, TrayEvent::Open),
            Self::entry(&self.labels.quit, TrayEvent::Quit),
        ]
    }

    fn watcher_online(&self) {
        self.online.store(true, Relaxed);
    }

    /// The panel went away: show the window so the app is not left running unseen.
    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        self.online.store(false, Relaxed);
        self.send(TrayEvent::Open);
        true
    }
}

fn decode_icon(bytes: &[u8]) -> Result<ksni::Icon, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Rgba {
        return Err(format!("unsupported colour type {:?}", info.color_type));
    }
    buf.truncate(info.buffer_size());
    Ok(ksni::Icon {
        width: i32::try_from(info.width).map_err(|e| e.to_string())?,
        height: i32::try_from(info.height).map_err(|e| e.to_string())?,
        data: linuxlogic::argb(buf),
    })
}

pub struct Tray {
    handle: Handle<Item>,
    events: Receiver<TrayEvent>,
    online: Arc<AtomicBool>,
}

impl Tray {
    /// Fails without a session bus. A desktop that shows no tray icons leaves it invisible; a
    /// panel that starts after us (login) gets the icon then.
    pub fn new(
        icon_png: &[u8],
        labels: &TrayLabels,
        presets: &[(String, String)],
        selected: &str,
    ) -> Result<Self, TrayError> {
        let (sender, events) = channel();
        let online = Arc::new(AtomicBool::new(true));
        let item = Item {
            icon: decode_icon(icon_png).map_err(TrayError::Create)?,
            labels: labels.clone(),
            enabled: true,
            presets: presets.to_vec(),
            selected: selected.to_owned(),
            events: sender,
            online: Arc::clone(&online),
        };
        let handle = item
            .assume_sni_available(true)
            .spawn()
            .map_err(|e| TrayError::Create(e.to_string()))?;
        Ok(Self {
            handle,
            events,
            online,
        })
    }

    fn update(&self, change: impl FnOnce(&mut Item)) {
        if self.handle.update(change).is_none() {
            log::warn!("the tray service has stopped");
        }
    }

    pub fn set_labels(&self, labels: &TrayLabels) {
        self.update(|item| item.labels = labels.clone());
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.update(|item| item.enabled = enabled);
    }

    pub fn set_presets(&mut self, presets: &[(String, String)], selected: &str) {
        self.update(|item| {
            item.presets = presets.to_vec();
            selected.clone_into(&mut item.selected);
        });
    }

    pub fn poll(&self) -> Vec<TrayEvent> {
        self.events.try_iter().collect()
    }

    /// Whether the icon is on screen right now.
    pub fn visible(&self) -> bool {
        self.online.load(Relaxed) && !self.handle.is_closed()
    }
}
