use std::borrow::Cow;
use std::mem::{size_of, size_of_val};
use std::slice;

use wgpu::{
    AddressMode, BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, Buffer, BufferAddress, BufferBindingType,
    BufferDescriptor, BufferUsages, ColorTargetState, ColorWrites, Device, Extent3d, FilterMode,
    FragmentState, MipmapFilterMode, MultisampleState, PipelineCompilationOptions,
    PipelineLayoutDescriptor, PrimitiveState, Queue, RenderPipeline, RenderPipelineDescriptor,
    SamplerBindingType, SamplerDescriptor, ShaderModuleDescriptor, ShaderSource, ShaderStages,
    TexelCopyBufferLayout, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType,
    TextureUsages, TextureViewDimension, VertexBufferLayout, VertexState, VertexStepMode,
};
use winit::dpi::PhysicalSize;

use crate::{Color, Frame, GlyphCommand, RectCommand, RenderCommand, TextCommand};

const ATLAS_COLUMNS: u32 = 16;
const ATLAS_ROWS: u32 = 8;
const GLYPH_WIDTH: u32 = 8;
const GLYPH_HEIGHT: u32 = 8;
const ATLAS_WIDTH: u32 = ATLAS_COLUMNS * GLYPH_WIDTH;
const ATLAS_HEIGHT: u32 = ATLAS_ROWS * GLYPH_HEIGHT;
const ATLAS_GLYPH_COUNT: u32 = ATLAS_COLUMNS * ATLAS_ROWS;
const INITIAL_INSTANCE_CAPACITY: usize = 1024;

const TERMINAL_SHADER: &str = include_str!("terminal.wgsl");

pub struct TerminalRenderer {
    pipeline: RenderPipeline,
    bind_group: BindGroup,
    globals_buffer: Buffer,
    instance_buffer: Buffer,
    instance_capacity: usize,
}

impl TerminalRenderer {
    pub fn new(device: &Device, queue: &Queue, surface_format: TextureFormat) -> Self {
        let atlas_texture = device.create_texture(&TextureDescriptor {
            label: Some("engine-terminal-atlas"),
            size: Extent3d {
                width: ATLAS_WIDTH,
                height: ATLAS_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_data = build_glyph_atlas();

        // This atlas is tiny and uploaded once, so Queue::write_texture keeps the setup simple.
        queue.write_texture(
            atlas_texture.as_image_copy(),
            &atlas_data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS_WIDTH),
                rows_per_image: Some(ATLAS_HEIGHT),
            },
            Extent3d {
                width: ATLAS_WIDTH,
                height: ATLAS_HEIGHT,
                depth_or_array_layers: 1,
            },
        );

        let atlas_view = atlas_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("engine-terminal-sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let globals_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("engine-terminal-globals"),
            size: size_of::<GlobalsRaw>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_buffer = create_instance_buffer(device, INITIAL_INSTANCE_CAPACITY);

        let bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("engine-terminal-bind-group-layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: false },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::NonFiltering),
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("engine-terminal-bind-group"),
            layout: &bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&atlas_view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: globals_buffer.as_entire_binding(),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("engine-terminal-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("engine-terminal-shader"),
            source: ShaderSource::Wgsl(Cow::Borrowed(TERMINAL_SHADER)),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("engine-terminal-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[GlyphInstance::LAYOUT],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(ColorTargetState {
                    format: surface_format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group,
            globals_buffer,
            instance_buffer,
            instance_capacity: INITIAL_INSTANCE_CAPACITY,
        }
    }

    pub fn prepare(
        &mut self,
        device: &Device,
        queue: &Queue,
        frame: &Frame,
        surface_size: PhysicalSize<u32>,
        clear: Color,
    ) -> u32 {
        let terminal = TerminalFrame::build(frame, clear);
        let globals = GlobalsRaw::new(surface_size, terminal.width, terminal.height);
        let instances = terminal.into_instances();

        if instances.len() > self.instance_capacity {
            self.instance_capacity = instances.len().next_power_of_two();
            self.instance_buffer = create_instance_buffer(device, self.instance_capacity);
        }

        queue.write_buffer(&self.globals_buffer, 0, bytes_of(&globals));
        if !instances.is_empty() {
            queue.write_buffer(&self.instance_buffer, 0, slice_as_bytes(&instances));
        }
        instances.len() as u32
    }

    pub fn draw<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>, instance_count: u32) {
        if instance_count == 0 {
            return;
        }

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        render_pass.draw(0..6, 0..instance_count);
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GlobalsRaw {
    surface_and_origin: [f32; 4],
    cell_size_and_padding: [f32; 4],
    glyph_and_atlas_size: [f32; 4],
}

impl GlobalsRaw {
    fn new(surface_size: PhysicalSize<u32>, terminal_width: u32, terminal_height: u32) -> Self {
        let logical_width = terminal_width.max(1) as f32 * GLYPH_WIDTH as f32;
        let logical_height = terminal_height.max(1) as f32 * GLYPH_HEIGHT as f32;
        let fit = (surface_size.width as f32 / logical_width)
            .min(surface_size.height as f32 / logical_height);
        let scale = if fit >= 1.0 {
            fit.floor()
        } else {
            fit.max(0.25)
        };
        let cell_width = GLYPH_WIDTH as f32 * scale;
        let cell_height = GLYPH_HEIGHT as f32 * scale;
        let terminal_pixel_width = terminal_width as f32 * cell_width;
        let terminal_pixel_height = terminal_height as f32 * cell_height;

        Self {
            surface_and_origin: [
                surface_size.width as f32,
                surface_size.height as f32,
                (surface_size.width as f32 - terminal_pixel_width) * 0.5,
                (surface_size.height as f32 - terminal_pixel_height) * 0.5,
            ],
            cell_size_and_padding: [cell_width, cell_height, 0.0, 0.0],
            glyph_and_atlas_size: [
                GLYPH_WIDTH as f32,
                GLYPH_HEIGHT as f32,
                ATLAS_WIDTH as f32,
                ATLAS_HEIGHT as f32,
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct GlyphInstance {
    cell_pos: [f32; 2],
    atlas_cell: [f32; 2],
    foreground: [f32; 4],
    background: [f32; 4],
}

impl GlyphInstance {
    const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
        array_stride: size_of::<Self>() as BufferAddress,
        step_mode: VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4],
    };
}

#[derive(Clone, Copy)]
struct TerminalCell {
    background: Color,
    foreground: Color,
    glyph: u8,
}

impl TerminalCell {
    fn new(background: Color) -> Self {
        Self {
            background,
            foreground: Color::WHITE,
            glyph: b' ',
        }
    }
}

struct TerminalFrame {
    width: u32,
    height: u32,
    cells: Vec<TerminalCell>,
}

impl TerminalFrame {
    fn build(frame: &Frame, clear: Color) -> Self {
        let (width, height) = frame_bounds(frame);
        let mut cells = vec![TerminalCell::new(clear); (width * height) as usize];
        let mut ordered = frame
            .commands()
            .iter()
            .enumerate()
            .filter_map(|(order, command)| match command {
                RenderCommand::Clear(_) => None,
                RenderCommand::Rect(command) => Some((command.layer, order, command.kind())),
                RenderCommand::Glyph(command) => Some((command.layer, order, command.kind())),
                RenderCommand::Text(command) => Some((command.layer, order, command.kind())),
            })
            .collect::<Vec<_>>();
        ordered.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));

        for (_, _, command) in ordered {
            match command {
                CommandRef::Rect(command) => apply_rect(&mut cells, width, height, command),
                CommandRef::Glyph(command) => apply_glyph(&mut cells, width, height, command),
                CommandRef::Text(command) => apply_text(&mut cells, width, height, command),
            }
        }

        Self {
            width,
            height,
            cells,
        }
    }

    fn into_instances(self) -> Vec<GlyphInstance> {
        self.cells
            .into_iter()
            .enumerate()
            .map(|(index, cell)| {
                let index = index as u32;
                let glyph = cell.glyph as u32;
                GlyphInstance {
                    cell_pos: [(index % self.width) as f32, (index / self.width) as f32],
                    atlas_cell: [
                        (glyph % ATLAS_COLUMNS) as f32,
                        (glyph / ATLAS_COLUMNS) as f32,
                    ],
                    foreground: color_to_array(cell.foreground),
                    background: color_to_array(cell.background),
                }
            })
            .collect()
    }
}

enum CommandRef<'a> {
    Rect(&'a RectCommand),
    Glyph(&'a GlyphCommand),
    Text(&'a TextCommand),
}

trait CommandKind<'a> {
    fn kind(&'a self) -> CommandRef<'a>;
}

impl<'a> CommandKind<'a> for RectCommand {
    fn kind(&'a self) -> CommandRef<'a> {
        CommandRef::Rect(self)
    }
}

impl<'a> CommandKind<'a> for GlyphCommand {
    fn kind(&'a self) -> CommandRef<'a> {
        CommandRef::Glyph(self)
    }
}

impl<'a> CommandKind<'a> for TextCommand {
    fn kind(&'a self) -> CommandRef<'a> {
        CommandRef::Text(self)
    }
}

fn apply_rect(cells: &mut [TerminalCell], width: u32, height: u32, command: &RectCommand) {
    for dy in 0..command.height {
        for dx in 0..command.width {
            if let Some(cell) = cell_at_mut(
                cells,
                width,
                height,
                command.position.x + dx as i32,
                command.position.y + dy as i32,
            ) {
                *cell = TerminalCell::new(command.color);
            }
        }
    }
}

fn apply_glyph(cells: &mut [TerminalCell], width: u32, height: u32, command: &GlyphCommand) {
    if let Some(cell) = cell_at_mut(cells, width, height, command.position.x, command.position.y) {
        *cell = TerminalCell {
            background: command.background,
            foreground: command.foreground,
            glyph: atlas_index(command.glyph),
        };
    }
}

fn apply_text(cells: &mut [TerminalCell], width: u32, height: u32, command: &TextCommand) {
    let mut x = command.position.x;
    let mut y = command.position.y;
    for glyph in command.content.chars() {
        match glyph {
            '\r' => {}
            '\n' => {
                x = command.position.x;
                y += 1;
            }
            _ => {
                if let Some(cell) = cell_at_mut(cells, width, height, x, y) {
                    cell.glyph = atlas_index(glyph);
                    cell.foreground = command.color;
                }
                x += 1;
            }
        }
    }
}

fn cell_at_mut(
    cells: &mut [TerminalCell],
    width: u32,
    height: u32,
    x: i32,
    y: i32,
) -> Option<&mut TerminalCell> {
    if x < 0 || y < 0 {
        return None;
    }
    let (x, y) = (x as u32, y as u32);
    if x >= width || y >= height {
        return None;
    }
    cells.get_mut((y * width + x) as usize)
}

fn frame_bounds(frame: &Frame) -> (u32, u32) {
    let mut max_x = 1i32;
    let mut max_y = 1i32;

    for command in frame.commands() {
        match command {
            RenderCommand::Clear(_) => {}
            RenderCommand::Rect(command) => {
                max_x = max_x.max(command.position.x.saturating_add(command.width as i32));
                max_y = max_y.max(command.position.y.saturating_add(command.height as i32));
            }
            RenderCommand::Glyph(command) => {
                max_x = max_x.max(command.position.x.saturating_add(1));
                max_y = max_y.max(command.position.y.saturating_add(1));
            }
            RenderCommand::Text(command) => {
                let mut x = command.position.x;
                let mut y = command.position.y;
                let mut line_max_x = x;
                for glyph in command.content.chars() {
                    match glyph {
                        '\r' => {}
                        '\n' => {
                            line_max_x = line_max_x.max(x);
                            x = command.position.x;
                            y += 1;
                        }
                        _ => {
                            x += 1;
                            line_max_x = line_max_x.max(x);
                        }
                    }
                }
                max_x = max_x.max(line_max_x);
                max_y = max_y.max(y.saturating_add(1));
            }
        }
    }

    (max_x.max(1) as u32, max_y.max(1) as u32)
}

fn create_instance_buffer(device: &Device, capacity: usize) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("engine-terminal-instances"),
        size: (capacity.max(1) * size_of::<GlyphInstance>()) as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn build_glyph_atlas() -> Vec<u8> {
    let width = ATLAS_WIDTH as usize;
    let height = ATLAS_HEIGHT as usize;
    let mut atlas = vec![0u8; width * height];

    for glyph in 0..ATLAS_GLYPH_COUNT {
        let cell_x = (glyph % ATLAS_COLUMNS) as usize * GLYPH_WIDTH as usize;
        let cell_y = (glyph / ATLAS_COLUMNS) as usize * GLYPH_HEIGHT as usize;
        for (row, bits) in glyph_bitmap(char::from_u32(glyph).unwrap_or('?'))
            .into_iter()
            .enumerate()
        {
            for col in 0..8 {
                if bits & (0x80 >> col) != 0 {
                    atlas[(cell_y + row) * width + cell_x + col] = 255;
                }
            }
        }
    }

    atlas
}

fn glyph_bitmap(mut glyph: char) -> [u8; GLYPH_HEIGHT as usize] {
    if !glyph.is_ascii() {
        glyph = '?';
    }
    if glyph.is_ascii_lowercase() {
        glyph = glyph.to_ascii_uppercase();
    }

    match glyph {
        ' ' => [0, 0, 0, 0, 0, 0, 0, 0],
        '!' => [0x18, 0x18, 0x18, 0x18, 0x18, 0x00, 0x18, 0x00],
        '"' => [0x24, 0x24, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00],
        '#' => [0x24, 0x24, 0x7E, 0x24, 0x7E, 0x24, 0x24, 0x00],
        '(' => [0x0C, 0x10, 0x20, 0x20, 0x20, 0x10, 0x0C, 0x00],
        ')' => [0x30, 0x08, 0x04, 0x04, 0x04, 0x08, 0x30, 0x00],
        '+' => [0x00, 0x10, 0x10, 0x7C, 0x10, 0x10, 0x00, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x10, 0x20],
        '-' => [0x00, 0x00, 0x00, 0x7C, 0x00, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x18, 0x18, 0x00],
        '/' => [0x02, 0x04, 0x08, 0x10, 0x20, 0x40, 0x80, 0x00],
        '0' => [0x38, 0x44, 0x4C, 0x54, 0x64, 0x44, 0x38, 0x00],
        '1' => [0x10, 0x30, 0x10, 0x10, 0x10, 0x10, 0x38, 0x00],
        '2' => [0x38, 0x44, 0x04, 0x08, 0x10, 0x20, 0x7C, 0x00],
        '3' => [0x7C, 0x08, 0x10, 0x18, 0x04, 0x44, 0x38, 0x00],
        '4' => [0x08, 0x18, 0x28, 0x48, 0x7C, 0x08, 0x08, 0x00],
        '5' => [0x7C, 0x40, 0x78, 0x04, 0x04, 0x44, 0x38, 0x00],
        '6' => [0x38, 0x44, 0x40, 0x78, 0x44, 0x44, 0x38, 0x00],
        '7' => [0x7C, 0x04, 0x08, 0x10, 0x20, 0x20, 0x20, 0x00],
        '8' => [0x38, 0x44, 0x44, 0x38, 0x44, 0x44, 0x38, 0x00],
        '9' => [0x38, 0x44, 0x44, 0x3C, 0x04, 0x44, 0x38, 0x00],
        ':' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x00, 0x00],
        ';' => [0x00, 0x18, 0x18, 0x00, 0x18, 0x18, 0x10, 0x20],
        '=' => [0x00, 0x00, 0x7C, 0x00, 0x7C, 0x00, 0x00, 0x00],
        '?' => [0x38, 0x44, 0x04, 0x08, 0x10, 0x00, 0x10, 0x00],
        '@' => [0x38, 0x44, 0x5C, 0x54, 0x5C, 0x40, 0x38, 0x00],
        'A' => [0x38, 0x44, 0x44, 0x7C, 0x44, 0x44, 0x44, 0x00],
        'B' => [0x78, 0x44, 0x44, 0x78, 0x44, 0x44, 0x78, 0x00],
        'C' => [0x38, 0x44, 0x40, 0x40, 0x40, 0x44, 0x38, 0x00],
        'D' => [0x78, 0x44, 0x44, 0x44, 0x44, 0x44, 0x78, 0x00],
        'E' => [0x7C, 0x40, 0x40, 0x78, 0x40, 0x40, 0x7C, 0x00],
        'F' => [0x7C, 0x40, 0x40, 0x78, 0x40, 0x40, 0x40, 0x00],
        'G' => [0x38, 0x44, 0x40, 0x5C, 0x44, 0x44, 0x38, 0x00],
        'H' => [0x44, 0x44, 0x44, 0x7C, 0x44, 0x44, 0x44, 0x00],
        'I' => [0x7C, 0x10, 0x10, 0x10, 0x10, 0x10, 0x7C, 0x00],
        'J' => [0x1C, 0x08, 0x08, 0x08, 0x08, 0x48, 0x30, 0x00],
        'K' => [0x44, 0x48, 0x50, 0x60, 0x50, 0x48, 0x44, 0x00],
        'L' => [0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x7C, 0x00],
        'M' => [0x44, 0x6C, 0x54, 0x54, 0x44, 0x44, 0x44, 0x00],
        'N' => [0x44, 0x64, 0x64, 0x54, 0x4C, 0x4C, 0x44, 0x00],
        'O' => [0x38, 0x44, 0x44, 0x44, 0x44, 0x44, 0x38, 0x00],
        'P' => [0x78, 0x44, 0x44, 0x78, 0x40, 0x40, 0x40, 0x00],
        'Q' => [0x38, 0x44, 0x44, 0x44, 0x54, 0x48, 0x34, 0x00],
        'R' => [0x78, 0x44, 0x44, 0x78, 0x50, 0x48, 0x44, 0x00],
        'S' => [0x3C, 0x40, 0x40, 0x38, 0x04, 0x04, 0x78, 0x00],
        'T' => [0x7C, 0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x00],
        'U' => [0x44, 0x44, 0x44, 0x44, 0x44, 0x44, 0x38, 0x00],
        'V' => [0x44, 0x44, 0x44, 0x44, 0x44, 0x28, 0x10, 0x00],
        'W' => [0x44, 0x44, 0x44, 0x54, 0x54, 0x6C, 0x44, 0x00],
        'X' => [0x44, 0x44, 0x28, 0x10, 0x28, 0x44, 0x44, 0x00],
        'Y' => [0x44, 0x44, 0x28, 0x10, 0x10, 0x10, 0x10, 0x00],
        'Z' => [0x7C, 0x04, 0x08, 0x10, 0x20, 0x40, 0x7C, 0x00],
        _ => glyph_bitmap('?'),
    }
}

fn atlas_index(glyph: char) -> u8 {
    if glyph.is_ascii() {
        glyph as u8
    } else {
        b'?'
    }
}

fn color_to_array(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.a]
}

fn bytes_of<T>(value: &T) -> &[u8] {
    unsafe { slice::from_raw_parts((value as *const T).cast::<u8>(), size_of::<T>()) }
}

fn slice_as_bytes<T>(values: &[T]) -> &[u8] {
    unsafe { slice::from_raw_parts(values.as_ptr().cast::<u8>(), size_of_val(values)) }
}
