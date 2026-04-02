# A Cursed Adventure

A Cursed Adventure is a terminal-inspired 2D game built in Rust with a small custom engine boundary.

The project keeps the game and engine separate in code, but ships them together as one executable. Right now the focus is a playable ASCII-style prototype with a `wgpu` renderer, `winit` runtime, and a simple grid-based game loop.

## Current Status

- `v0.1` playable prototype
- terminal-style ASCII renderer running through `wgpu`
- grid-based movement, walls, floor tiles, and message log
- Rust workspace split into `engine`, `game`, and `app`

## Controls

- `WASD` or arrow keys: move
- `Enter` or `Space`: confirm
- `Backspace`: cancel
- `Escape`: quit

## Run

```bash
cargo run -p a-cursed-adventure
```

## Workspace

- `crates/engine`: runtime, input, frame commands, and rendering path
- `crates/game`: gameplay state, map logic, and render intents
- `crates/app`: final executable that wires the game and engine together

## Design Direction

- keep the engine small and game-first
- keep gameplay logic separate from renderer details
- grow from a tiny playable vertical slice instead of building a generic engine first
- preserve the feel of a terminal game while allowing more expressive visuals over time

## Next Steps

1. Improve the terminal renderer and compositor split.
2. Expand the gameplay loop beyond simple movement.
3. Add more world interaction, UI, and presentation polish.

## License

This project is licensed under `GPL-3.0-only`. See [LICENSE](./LICENSE).
