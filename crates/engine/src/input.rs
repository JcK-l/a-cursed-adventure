use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    Confirm,
    Cancel,
}

#[derive(Clone, Debug, Default)]
pub struct InputState {
    pressed: BTreeSet<Action>,
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_pressed(actions: impl IntoIterator<Item = Action>) -> Self {
        let mut input = Self::default();
        for action in actions {
            input.press(action);
        }
        input
    }

    pub fn press(&mut self, action: Action) {
        self.pressed.insert(action);
    }

    pub fn is_pressed(&self, action: Action) -> bool {
        self.pressed.contains(&action)
    }
}
