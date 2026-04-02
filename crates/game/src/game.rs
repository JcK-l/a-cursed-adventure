use engine::{
    Action, Color, Frame, Game, GameMetadata, GlyphCommand, GridPoint, RectCommand, TextCommand,
    UpdateContext,
};

use crate::{
    log::MessageLog,
    map::{Tile, TileMap},
    player::Player,
};

pub struct CursedAdventure {
    map: TileMap,
    player: Player,
    log: MessageLog,
}

impl Default for CursedAdventure {
    fn default() -> Self {
        let mut log = MessageLog::default();
        log.push("Booting A Cursed Adventure v0.1.");
        log.push("A terminal-born adventure is waking up.");

        Self {
            map: TileMap::default(),
            player: Player::new(GridPoint::new(3, 3)),
            log,
        }
    }
}

impl CursedAdventure {
    fn try_move_player(&mut self, offset: GridPoint) {
        let next = GridPoint::new(
            self.player.position.x + offset.x,
            self.player.position.y + offset.y,
        );

        if self.map.is_walkable(next) {
            self.player.position = next;
            self.log
                .push(format!("Player moved to ({}, {}).", next.x, next.y));
        } else {
            self.log.push("You bump into a wall.");
        }
    }
}

impl Game for CursedAdventure {
    fn metadata(&self) -> GameMetadata {
        GameMetadata {
            title: "A Cursed Adventure",
            version: "0.1.0",
        }
    }

    fn update(&mut self, ctx: &UpdateContext<'_>) {
        if ctx.input.is_pressed(Action::MoveLeft) {
            self.try_move_player(GridPoint::new(-1, 0));
        } else if ctx.input.is_pressed(Action::MoveRight) {
            self.try_move_player(GridPoint::new(1, 0));
        } else if ctx.input.is_pressed(Action::MoveUp) {
            self.try_move_player(GridPoint::new(0, -1));
        } else if ctx.input.is_pressed(Action::MoveDown) {
            self.try_move_player(GridPoint::new(0, 1));
        }
    }

    fn render(&self, frame: &mut Frame) {
        frame.clear(Color::rgb(0.05, 0.06, 0.08));

        for (position, tile) in self.map.iter() {
            let (glyph, foreground, background) = match tile {
                Tile::Wall => (
                    '#',
                    Color::rgb(0.78, 0.84, 0.92),
                    Color::rgb(0.14, 0.17, 0.22),
                ),
                Tile::Floor => (
                    '.',
                    Color::rgb(0.36, 0.42, 0.50),
                    Color::rgb(0.08, 0.09, 0.12),
                ),
            };

            frame.glyph(GlyphCommand {
                glyph,
                position,
                foreground,
                background,
                layer: 0,
            });
        }

        frame.glyph(GlyphCommand {
            glyph: '@',
            position: self.player.position,
            foreground: Color::rgb(0.98, 0.96, 0.80),
            background: Color::rgb(0.18, 0.21, 0.27),
            layer: 1,
        });

        let log_top = self.map.height() + 1;
        frame.rect(RectCommand {
            position: GridPoint::new(0, log_top),
            width: self.map.width() as u32,
            height: 5,
            color: Color::rgb(0.10, 0.12, 0.16),
            layer: 0,
        });

        frame.text(TextCommand {
            content: "A Cursed Adventure 0.1".to_string(),
            position: GridPoint::new(1, log_top),
            color: Color::rgb(0.84, 0.90, 1.0),
            layer: 2,
        });

        for (index, line) in self.log.recent(3).into_iter().enumerate() {
            frame.text(TextCommand {
                content: line.to_string(),
                position: GridPoint::new(1, log_top + 2 + index as i32),
                color: Color::WHITE,
                layer: 2,
            });
        }
    }
}
