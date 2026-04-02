use engine::GridPoint;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Wall,
    Floor,
}

#[derive(Clone, Debug)]
pub struct TileMap {
    width: i32,
    height: i32,
    tiles: Vec<Tile>,
}

impl Default for TileMap {
    fn default() -> Self {
        let width = 24;
        let height = 14;
        let mut tiles = vec![Tile::Floor; (width * height) as usize];

        for y in 0..height {
            for x in 0..width {
                let is_border = x == 0 || y == 0 || x == width - 1 || y == height - 1;
                let is_pillar = (x == 8 || x == 15) && y > 3 && y < height - 3;

                if is_border || is_pillar {
                    let index = (y * width + x) as usize;
                    tiles[index] = Tile::Wall;
                }
            }
        }

        Self {
            width,
            height,
            tiles,
        }
    }
}

impl TileMap {
    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn is_walkable(&self, position: GridPoint) -> bool {
        matches!(self.tile_at(position), Some(Tile::Floor))
    }

    pub fn iter(&self) -> impl Iterator<Item = (GridPoint, Tile)> + '_ {
        self.tiles.iter().copied().enumerate().map(|(index, tile)| {
            let x = index as i32 % self.width;
            let y = index as i32 / self.width;
            (GridPoint::new(x, y), tile)
        })
    }

    fn tile_at(&self, position: GridPoint) -> Option<Tile> {
        if position.x < 0 || position.y < 0 || position.x >= self.width || position.y >= self.height
        {
            return None;
        }

        let index = (position.y * self.width + position.x) as usize;
        self.tiles.get(index).copied()
    }
}
