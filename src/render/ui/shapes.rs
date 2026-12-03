use macroquad::prelude::*;
use std::sync::LazyLock;

// The HUD uses the same 20-sided discs and 30-sided outlines at different positions and radii.
const DISC: usize = 20;
const RING: usize = 30;
static DISC_POINTS: LazyLock<[Vec2; DISC]> = LazyLock::new(unit_circle);
static RING_POINTS: LazyLock<[Vec2; RING]> = LazyLock::new(unit_circle);
static DISC_INDICES: LazyLock<[u16; DISC * 3]> = LazyLock::new(|| {
    std::array::from_fn(|i| match i % 3 {
        0 => 0,
        1 => (1 + i / 3) as u16,
        _ => (1 + (i / 3 + 1) % DISC) as u16,
    })
});
static RING_INDICES: LazyLock<[u16; RING * 6]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let inner = (i / 6 * 2) as u16;
        let next = (inner + 2) % (2 * RING as u16);
        [inner, inner + 1, next, next, inner + 1, next + 1][i % 6]
    })
});

fn unit_circle<const N: usize>() -> [Vec2; N] {
    std::array::from_fn(|i| Vec2::from_angle(i as f32 / N as f32 * std::f32::consts::TAU))
}

fn submit(vertices: &[Vertex], indices: &[u16]) {
    // Called on the window thread. Macroquad copies both slices into its current batch.
    let gl = unsafe { get_internal_gl().quad_gl };
    gl.texture(None);
    gl.draw_mode(DrawMode::Triangles);
    gl.geometry(vertices, indices);
}

pub(super) fn draw_circle(x: f32, y: f32, radius: f32, color: Color) {
    let mut vertices = [Vertex::new(x, y, 0.0, 0.0, 0.0, color); DISC + 1];
    for (vertex, unit) in vertices[1..].iter_mut().zip(DISC_POINTS.iter()) {
        *vertex = Vertex::new(x + radius * unit.x, y + radius * unit.y, 0.0, unit.x, unit.y, color);
    }
    submit(&vertices, &*DISC_INDICES);
}

pub(super) fn draw_circle_lines(x: f32, y: f32, radius: f32, thickness: f32, color: Color) {
    let vertices: [Vertex; RING * 2] = std::array::from_fn(|i| {
        let unit = RING_POINTS[i / 2];
        let r = if i % 2 == 0 { radius } else { radius + thickness };
        Vertex::new(x + r * unit.x, y + r * unit.y, 0.0, 0.0, 0.0, color)
    });
    submit(&vertices, &*RING_INDICES);
}
