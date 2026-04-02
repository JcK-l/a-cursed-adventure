mod game;
mod log;
mod map;
mod player;

pub use game::CursedAdventure;

pub fn create_game() -> CursedAdventure {
    CursedAdventure::default()
}
