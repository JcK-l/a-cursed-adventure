fn main() -> Result<(), Box<dyn std::error::Error>> {
    engine::Engine::new(game::create_game()).run()
}
