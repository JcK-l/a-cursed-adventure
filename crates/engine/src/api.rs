use crate::{Frame, InputState, TimeState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameMetadata {
    pub title: &'static str,
    pub version: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetHint {
    pub id: &'static str,
    pub path: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct InitContext {
    asset_hints: Vec<AssetHint>,
}

impl InitContext {
    pub fn register_asset_hint(&mut self, id: &'static str, path: &'static str) {
        self.asset_hints.push(AssetHint { id, path });
    }

    pub fn asset_hints(&self) -> &[AssetHint] {
        &self.asset_hints
    }
}

pub struct UpdateContext<'a> {
    pub input: &'a InputState,
    pub time: &'a TimeState,
}

pub trait Game {
    fn metadata(&self) -> GameMetadata;

    fn init(&mut self, _ctx: &mut InitContext) {}

    fn update(&mut self, ctx: &UpdateContext<'_>);

    fn render(&self, frame: &mut Frame);
}
