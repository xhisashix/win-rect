use std::collections::HashMap;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT,
};

use crate::config::HotkeyBinding;
use crate::layout::Action;

pub struct HotkeyManager {
    registered: HashMap<i32, Action>,
}

impl HotkeyManager {
    pub fn new() -> Self {
        Self {
            registered: HashMap::new(),
        }
    }

    /// Registers all configured hotkeys for `hwnd`.
    /// Returns human-readable warnings for any hotkeys that failed to register
    /// (for example, when another application already owns the shortcut).
    pub fn register_all(&mut self, hwnd: HWND, bindings: &[(Action, HotkeyBinding)]) -> Vec<String> {
        self.unregister_all(hwnd);

        let mut warnings = Vec::new();
        for (idx, &(action, binding)) in bindings.iter().enumerate() {
            let id = (idx as i32) + 1;
            let modifiers = HOT_KEY_MODIFIERS(binding.modifiers) | MOD_NOREPEAT;

            let result = unsafe { RegisterHotKey(hwnd, id, modifiers, binding.vk) };
            match result {
                Ok(()) => {
                    self.registered.insert(id, action);
                }
                Err(err) => {
                    warnings.push(format!("Failed to register {:?} (id={}): {}", action, id, err));
                }
            }
        }

        warnings
    }

    pub fn unregister_all(&mut self, hwnd: HWND) {
        for id in self.registered.keys().copied() {
            let _ = unsafe { UnregisterHotKey(hwnd, id) };
        }
        self.registered.clear();
    }

    pub fn resolve(&self, id: i32) -> Option<Action> {
        self.registered.get(&id).copied()
    }
}

impl Default for HotkeyManager {
    fn default() -> Self {
        Self::new()
    }
}
