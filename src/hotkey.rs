use device_query::{DeviceQuery, DeviceState, Keycode};
use std::str::FromStr;

/// Mapeo simple de strings de config → Keycode.
pub fn parse_hotkey(s: &str) -> anyhow::Result<Keycode> {
    let k = s.trim();
    // Accept common aliases
    let upper = k.to_ascii_uppercase();
    let normalized = match upper.as_str() {
        "F9" => "F9",
        "F8" => "F8",
        "F10" => "F10",
        "PAUSE" | "BREAK" => "Pause",
        "RCTRL" | "RIGHTCTRL" | "RIGHT_CTRL" => "RControl",
        "LCTRL" | "LEFTCTRL" => "LControl",
        "RALT" | "RIGHTALT" | "RIGHT_ALT" => "RAlt",
        "SCROLLLOCK" | "SCROLL" => "ScrollLock",
        other => other,
    };

    Keycode::from_str(normalized).map_err(|_| {
        anyhow::anyhow!(
            "hotkey desconocido '{s}'. Ejemplos: F9, F8, F10, Pause, RControl, RAlt, ScrollLock"
        )
    })
}

pub struct HotkeyWatcher {
    device: DeviceState,
    key: Keycode,
    was_down: bool,
}

impl HotkeyWatcher {
    pub fn new(key: Keycode) -> Self {
        Self {
            device: DeviceState::new(),
            key,
            was_down: false,
        }
    }

    /// Edge-detect: true solo en el frame en que la tecla pasa de up→down.
    pub fn pressed_edge(&mut self) -> bool {
        let keys = self.device.get_keys();
        let down = keys.contains(&self.key);
        let edge = down && !self.was_down;
        self.was_down = down;
        edge
    }
}
