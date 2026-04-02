#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridPoint {
    pub x: i32,
    pub y: i32,
}

impl GridPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RectCommand {
    pub position: GridPoint,
    pub width: u32,
    pub height: u32,
    pub color: Color,
    pub layer: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlyphCommand {
    pub glyph: char,
    pub position: GridPoint,
    pub foreground: Color,
    pub background: Color,
    pub layer: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextCommand {
    pub content: String,
    pub position: GridPoint,
    pub color: Color,
    pub layer: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RenderCommand {
    Clear(Color),
    Rect(RectCommand),
    Glyph(GlyphCommand),
    Text(TextCommand),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    commands: Vec<RenderCommand>,
}

impl Frame {
    pub fn clear(&mut self, color: Color) {
        self.commands.push(RenderCommand::Clear(color));
    }

    pub fn rect(&mut self, command: RectCommand) {
        self.commands.push(RenderCommand::Rect(command));
    }

    pub fn glyph(&mut self, command: GlyphCommand) {
        self.commands.push(RenderCommand::Glyph(command));
    }

    pub fn text(&mut self, command: TextCommand) {
        self.commands.push(RenderCommand::Text(command));
    }

    pub fn commands(&self) -> &[RenderCommand] {
        &self.commands
    }
}
