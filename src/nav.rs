//! Page navigation history stack and mouse side-button (Mouse4/Mouse5) helpers.

/// Direction for back/forward page navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDir {
    Back,
    Forward,
}

impl NavDir {
    /// Maps a DOM `MouseEvent.button` value to a navigation direction.
    ///
    /// Standard W3C UI Events mouse button codes:
    /// - `3`: Fourth button (typically Browser Back / lower thumb side button)
    /// - `4`: Fifth button (typically Browser Forward / upper thumb side button)
    pub fn from_mouse_button(button: i16) -> Option<Self> {
        match button {
            3 => Some(Self::Back),
            4 => Some(Self::Forward),
            _ => None,
        }
    }
}

/// Browser-style linear navigation history stack with monotonic entry IDs for
/// lossless synchronization with `window.history` state.
#[derive(Debug, Clone)]
pub struct NavHistory<T: Copy + PartialEq> {
    entries: Vec<(u64, T)>,
    cursor: usize,
    next_id: u64,
}

impl<T: Copy + PartialEq> NavHistory<T> {
    const MAX_ENTRIES: usize = 128;

    pub fn new(initial: T) -> Self {
        Self {
            entries: vec![(0, initial)],
            cursor: 0,
            next_id: 1,
        }
    }

    pub fn current(&self) -> T {
        self.entries[self.cursor].1
    }

    pub fn current_id(&self) -> u64 {
        self.entries[self.cursor].0
    }

    pub fn can_go_back(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    /// Pushes a new page entry if it differs from the current entry.
    ///
    /// Truncates any forward entries ahead of the cursor (standard browser behavior)
    /// and returns the unique monotonic ID assigned to the pushed entry, or `None` if
    /// the entry matched the current page.
    pub fn push(&mut self, entry: T) -> Option<u64> {
        if self.current() == entry {
            return None;
        }
        self.entries.truncate(self.cursor + 1);
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push((id, entry));
        if self.entries.len() > Self::MAX_ENTRIES {
            let overflow = self.entries.len() - Self::MAX_ENTRIES;
            self.entries.drain(0..overflow);
        }
        self.cursor = self.entries.len() - 1;
        Some(id)
    }

    pub fn go_back(&mut self) -> Option<T> {
        if !self.can_go_back() {
            return None;
        }
        self.cursor -= 1;
        Some(self.current())
    }

    pub fn go_forward(&mut self) -> Option<T> {
        if !self.can_go_forward() {
            return None;
        }
        self.cursor += 1;
        Some(self.current())
    }

    /// Moves the cursor to the entry with the given monotonic `id` (used when
    /// handling browser `popstate` events).
    pub fn jump_to_id(&mut self, id: u64) -> Option<T> {
        let pos = self.entries.iter().position(|&(eid, _)| eid == id)?;
        self.cursor = pos;
        Some(self.current())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_side_buttons_map_to_back_and_forward_only() {
        assert_eq!(NavDir::from_mouse_button(0), None);
        assert_eq!(NavDir::from_mouse_button(1), None);
        assert_eq!(NavDir::from_mouse_button(2), None);
        assert_eq!(NavDir::from_mouse_button(3), Some(NavDir::Back));
        assert_eq!(NavDir::from_mouse_button(4), Some(NavDir::Forward));
        assert_eq!(NavDir::from_mouse_button(5), None);
    }

    #[test]
    fn nav_history_tracks_back_forward_dedup_and_branch_truncation() {
        let mut h = NavHistory::new("title");
        assert_eq!(h.current(), "title");
        assert_eq!(h.current_id(), 0);
        assert!(!h.can_go_back());
        assert!(!h.can_go_forward());

        // Consecutive identical push is ignored
        assert_eq!(h.push("title"), None);

        let id_lobby = h.push("lobby").expect("push lobby");
        let id_wiki = h.push("wiki").expect("push wiki");
        assert!(h.can_go_back());
        assert!(!h.can_go_forward());

        // Back -> Lobby -> Title
        assert_eq!(h.go_back(), Some("lobby"));
        assert_eq!(h.current_id(), id_lobby);
        assert!(h.can_go_back());
        assert!(h.can_go_forward());

        assert_eq!(h.go_back(), Some("title"));
        assert!(!h.can_go_back());
        assert_eq!(h.go_back(), None);

        // Forward -> Lobby -> Wiki
        assert_eq!(h.go_forward(), Some("lobby"));
        assert_eq!(h.go_forward(), Some("wiki"));
        assert_eq!(h.current_id(), id_wiki);
        assert_eq!(h.go_forward(), None);

        // Go back to Lobby, then branch to Settings -> clears Wiki from forward stack
        assert_eq!(h.go_back(), Some("lobby"));
        let id_settings = h.push("settings").expect("push settings");
        assert!(!h.can_go_forward());
        assert_eq!(h.jump_to_id(id_wiki), None, "truncated entry must be unreachable");
        assert_eq!(h.jump_to_id(0), Some("title"));
        assert_eq!(h.jump_to_id(id_settings), Some("settings"));
    }

    #[test]
    fn nav_history_caps_entries_and_keeps_ids_consistent() {
        let mut h = NavHistory::new(0u32);
        let mut last_id = 0;
        for step in 1..=200u32 {
            last_id = h.push(step).expect("distinct step must push");
        }
        assert_eq!(h.current(), 200);
        assert_eq!(h.current_id(), last_id);
        assert_eq!(h.jump_to_id(0), None, "evicted earliest entry should be dropped");
        assert!(h.can_go_back());
        assert_eq!(h.go_back(), Some(199));
        assert_eq!(h.jump_to_id(last_id), Some(200));
    }
}
