use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct TimeState {
    pub frame: u64,
    pub delta_seconds: f32,
    pub elapsed_seconds: f32,
}

impl TimeState {
    pub fn advance(&mut self, dt: Duration) {
        self.frame += 1;
        self.delta_seconds = dt.as_secs_f32();
        self.elapsed_seconds += self.delta_seconds;
    }
}
