use engine::GridPoint;

#[derive(Clone, Debug)]
pub struct Player {
    pub position: GridPoint,
}

impl Player {
    pub fn new(position: GridPoint) -> Self {
        Self { position }
    }
}
