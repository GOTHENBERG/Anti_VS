// Frozen microbenchmark for the 2026-12-04 performance audit.
// Both variants include clearing, splatting, blur, gradients and the summed-area table.
// See ../PERFORMANCE_AUDIT.md for the compiler invocation and measured workloads.

use glam::Vec2;
mod core {
    pub const MAP_WIDTH: f32 = 25920.0;
    pub const MAP_HEIGHT: f32 = 17280.0;
}
pub const CELL_SIZE: f32 = 128.0;
pub const CROWD_COLS: usize = 207;
pub const CROWD_ROWS: usize = 139;
pub const CROWD_CELLS: usize = CROWD_COLS * CROWD_ROWS; // 28,773
pub const CROWD_PRESSURE_WEIGHT: f32 = 0.45; // Коэффициент выталкивания из зон высокой плотности

/// Поле плотности и градиентов сплошной среды (Continuum Crowds Density Field).
/// Позволяет 20 000 мобов мгновенно избегать скоплений и течь как неньютоновская жидкость.
#[derive(Debug, Clone)]
pub struct CrowdDensityGrid {
    pub cols: usize,
    pub rows: usize,
    pub cell_size: f32,
    density: Vec<f32>,
    blurred: Vec<f32>,
    grad_x: Vec<f32>,
    grad_y: Vec<f32>,
    /// Интегральная таблица (Summed-Area Table) строится 1 раз за кадр из `density`
    /// и позволяет находить сумму мобов в любом прямоугольнике ровно за 4 чтения O(1).
    sat: Vec<f32>,
    active_indices: Vec<usize>,
    min_active_cx: usize,
    max_active_cx: usize,
    min_active_cy: usize,
    max_active_cy: usize,
}

impl Default for CrowdDensityGrid {
    fn default() -> Self {
        Self::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT)
    }
}

impl CrowdDensityGrid {
    pub fn new(width: f32, height: f32) -> Self {
        let cols = ((width / CELL_SIZE).ceil() as usize) + 4;
        let rows = ((height / CELL_SIZE).ceil() as usize) + 4;
        let total_cells = cols * rows;

        Self {
            cols,
            rows,
            cell_size: CELL_SIZE,
            density: vec![0.0; total_cells],
            blurred: vec![0.0; total_cells],
            grad_x: vec![0.0; total_cells],
            grad_y: vec![0.0; total_cells],
            sat: vec![0.0; total_cells],
            active_indices: Vec::with_capacity(16384),
            min_active_cx: usize::MAX,
            max_active_cx: 0,
            min_active_cy: usize::MAX,
            max_active_cy: 0,
        }
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        !self.active_indices.is_empty()
    }

    /// Быстрая, кристально чистая очистка через SIMD memset (.fill(0.0)) за ~0.01 мс.
    /// Полностью исключает призрачные хвосты данных и утечки векторов.
    #[inline]
    pub fn clear(&mut self) {
        if self.active_indices.is_empty() {
            return;
        }
        self.density.fill(0.0);
        self.blurred.fill(0.0);
        self.grad_x.fill(0.0);
        self.grad_y.fill(0.0);
        self.sat.fill(0.0);
        self.active_indices.clear();
        self.min_active_cx = usize::MAX;
        self.max_active_cx = 0;
        self.min_active_cy = usize::MAX;
        self.max_active_cy = 0;
    }

    #[inline(always)]
    pub fn cell_coords(&self, pos: Vec2) -> Option<(usize, usize)> {
        let offset_x = pos.x + self.cell_size * 2.0;
        let offset_y = pos.y + self.cell_size * 2.0;
        if offset_x < 0.0 || offset_y < 0.0 {
            return None;
        }
        let cx = (offset_x / self.cell_size) as usize;
        let cy = (offset_y / self.cell_size) as usize;
        if cx < self.cols && cy < self.rows {
            Some((cx, cy))
        } else {
            None
        }
    }

    /// Растеризация (Splatting) позиций мобов в сетку плотностей за O(N).
    pub fn splat_positions(&mut self, positions: &[Vec2]) {
        #[cfg(feature = "allocation-profile")]
        let _timing = scope(Section::DensitySplat);
        for &pos in positions {
            if let Some((cx, cy)) = self.cell_coords(pos) {
                let idx = cy * self.cols + cx;
                if self.density[idx] == 0.0 {
                    self.active_indices.push(idx);
                    self.min_active_cx = self.min_active_cx.min(cx);
                    self.max_active_cx = self.max_active_cx.max(cx);
                    self.min_active_cy = self.min_active_cy.min(cy);
                    self.max_active_cy = self.max_active_cy.max(cy);
                }
                self.density[idx] += 1.0;
            }
        }
    }

    /// Сглаживание 3x3 и аналитический расчет градиентов давления.
    /// Обрабатывает активные ячейки вместе с их 2-соседним ореолом (Halo),
    /// гарантируя непрерывность поля и корректное выталкивание на границах толпы.
    pub fn compute_blurred_gradients(&mut self) {
        if self.active_indices.is_empty() {
            return;
        }

        #[cfg(feature = "allocation-profile")]
        let blur_timing = scope(Section::DensityBlur);
        let cols = self.cols;
        let rows = self.rows;

        // Расширяем охват на 2 ячейки в стороны для честного вычисления ореола
        let min_x = self.min_active_cx.saturating_sub(2);
        let max_x = (self.max_active_cx + 2).min(cols - 1);
        let min_y = self.min_active_cy.saturating_sub(2);
        let max_y = (self.max_active_cy + 2).min(rows - 1);

        // 1. Сглаживание 3x3 внутри расширенного прямоугольника (кэш-линейный обход)
        for cy in min_y..=max_y {
            let row_cy = cy * cols;
            let ny_min = cy.saturating_sub(1);
            let ny_max = (cy + 1).min(rows - 1);

            for cx in min_x..=max_x {
                let nx_min = cx.saturating_sub(1);
                let nx_max = (cx + 1).min(cols - 1);

                let mut sum = 0.0f32;
                let mut count = 0.0f32;
                for ny in ny_min..=ny_max {
                    let row_ny = ny * cols;
                    for nx in nx_min..=nx_max {
                        sum += self.density[row_ny + nx];
                        count += 1.0;
                    }
                }
                self.blurred[row_cy + cx] = sum / count;
            }
        }

        // 2. Центральные разности для расчета градиента nabla rho
        for cy in min_y..=max_y {
            let row_cy = cy * cols;
            for cx in min_x..=max_x {
                let idx = row_cy + cx;
                let left = if cx > 0 {
                    self.blurred[idx - 1]
                } else {
                    self.blurred[idx]
                };
                let right = if cx + 1 < cols {
                    self.blurred[idx + 1]
                } else {
                    self.blurred[idx]
                };
                let down = if cy > 0 {
                    self.blurred[idx - cols]
                } else {
                    self.blurred[idx]
                };
                let up = if cy + 1 < rows {
                    self.blurred[idx + cols]
                } else {
                    self.blurred[idx]
                };

                self.grad_x[idx] = (right - left) * 0.5;
                self.grad_y[idx] = (up - down) * 0.5;
            }
        }

        #[cfg(feature = "allocation-profile")]
        drop(blur_timing);

        // 3. Построение Summed-Area Table (SAT) ровно 1 раз за кадр из raw density.
        // Обеспечивает мгновенный O(1) расчёт плотности для любого AoE-радиуса за 4 чтения из памяти.
        if cols > 0 && rows > 0 {
            #[cfg(feature = "allocation-profile")]
            let _timing = scope(Section::DensitySat);
            let mut first_row_prefix = 0.0f32;
            for cx in 0..cols {
                first_row_prefix += self.density[cx];
                self.sat[cx] = first_row_prefix;
            }
            for cy in 1..rows {
                let row = cy * cols;
                let prev_row = (cy - 1) * cols;
                let mut row_prefix = 0.0f32;
                for cx in 0..cols {
                    row_prefix += self.density[row + cx];
                    self.sat[row + cx] = self.sat[prev_row + cx] + row_prefix;
                }
            }
        }
    }

    pub fn compute_tiles(&mut self) {
        if self.active_indices.is_empty() {
            return;
        }

        #[cfg(feature = "allocation-profile")]
        let blur_timing = scope(Section::DensityBlur);
        let cols = self.cols;
        let rows = self.rows;

        // Расширяем охват на 2 ячейки в стороны для честного вычисления ореола
        let min_x = self.min_active_cx.saturating_sub(2);
        let max_x = (self.max_active_cx + 2).min(cols - 1);
        let min_y = self.min_active_cy.saturating_sub(2);
        let max_y = (self.max_active_cy + 2).min(rows - 1);

        const SIDE: usize = 8;
        let tile_cols = cols.div_ceil(SIDE);
        let tile_rows = rows.div_ceil(SIDE);
        if tile_cols > 63
            || tile_rows > 32
            || (max_x - min_x + 1) * (max_y - min_y + 1) <= 1024
            || self.active_indices.len() >= 2 * tile_cols * tile_rows
        {
            return self.compute_blurred_gradients();
        }
        let mut masks = [0u64; 32];
        for &cell in &self.active_indices {
            let x = cell % cols;
            let y = cell / cols;
            let x0 = x.saturating_sub(2) / SIDE;
            let x1 = (x + 2).min(cols - 1) / SIDE;
            let mask = ((1u64 << (x1 - x0 + 1)) - 1) << x0;
            for row in &mut masks[y.saturating_sub(2) / SIDE..=(y + 2).min(rows - 1) / SIDE] {
                *row |= mask;
            }
        }
        let marked: u32 = masks[..tile_rows].iter().map(|m| m.count_ones()).sum();
        if marked as usize * SIDE * SIDE * 4 >= (max_x - min_x + 1) * (max_y - min_y + 1) * 3 {
            return self.compute_blurred_gradients();
        }
        for (ty, &row) in masks[..tile_rows].iter().enumerate() {
            let mut bits = row;
            while bits != 0 {
                let tx = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let min_x = tx * SIDE;
                let max_x = (min_x + SIDE - 1).min(cols - 1);
                let min_y = ty * SIDE;
                let max_y = (min_y + SIDE - 1).min(rows - 1);
                // 1. Сглаживание 3x3 внутри расширенного прямоугольника (кэш-линейный обход)
                for cy in min_y..=max_y {
                    let row_cy = cy * cols;
                    let ny_min = cy.saturating_sub(1);
                    let ny_max = (cy + 1).min(rows - 1);

                    for cx in min_x..=max_x {
                        let nx_min = cx.saturating_sub(1);
                        let nx_max = (cx + 1).min(cols - 1);

                        let mut sum = 0.0f32;
                        let mut count = 0.0f32;
                        for ny in ny_min..=ny_max {
                            let row_ny = ny * cols;
                            for nx in nx_min..=nx_max {
                                sum += self.density[row_ny + nx];
                                count += 1.0;
                            }
                        }
                        self.blurred[row_cy + cx] = sum / count;
                    }
                }
            }
        }
        for (ty, &row) in masks[..tile_rows].iter().enumerate() {
            let mut bits = row;
            while bits != 0 {
                let tx = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let min_x = tx * SIDE;
                let max_x = (min_x + SIDE - 1).min(cols - 1);
                let min_y = ty * SIDE;
                let max_y = (min_y + SIDE - 1).min(rows - 1);
                // 2. Центральные разности для расчета градиента nabla rho
                for cy in min_y..=max_y {
                    let row_cy = cy * cols;
                    for cx in min_x..=max_x {
                        let idx = row_cy + cx;
                        let left = if cx > 0 {
                            self.blurred[idx - 1]
                        } else {
                            self.blurred[idx]
                        };
                        let right = if cx + 1 < cols {
                            self.blurred[idx + 1]
                        } else {
                            self.blurred[idx]
                        };
                        let down = if cy > 0 {
                            self.blurred[idx - cols]
                        } else {
                            self.blurred[idx]
                        };
                        let up = if cy + 1 < rows {
                            self.blurred[idx + cols]
                        } else {
                            self.blurred[idx]
                        };

                        self.grad_x[idx] = (right - left) * 0.5;
                        self.grad_y[idx] = (up - down) * 0.5;
                    }
                }
            }
        }
        #[cfg(feature = "allocation-profile")]
        drop(blur_timing);

        // 3. Построение Summed-Area Table (SAT) ровно 1 раз за кадр из raw density.
        // Обеспечивает мгновенный O(1) расчёт плотности для любого AoE-радиуса за 4 чтения из памяти.
        if cols > 0 && rows > 0 {
            #[cfg(feature = "allocation-profile")]
            let _timing = scope(Section::DensitySat);
            let mut first_row_prefix = 0.0f32;
            for cx in 0..cols {
                first_row_prefix += self.density[cx];
                self.sat[cx] = first_row_prefix;
            }
            for cy in 1..rows {
                let row = cy * cols;
                let prev_row = (cy - 1) * cols;
                let mut row_prefix = 0.0f32;
                for cx in 0..cols {
                    row_prefix += self.density[row + cx];
                    self.sat[row + cx] = self.sat[prev_row + cx] + row_prefix;
                }
            }
        }
    }
}

fn make_positions(count: usize, layout: usize, frame: usize) -> Vec<Vec2> {
    let mut state = 13579u32 + (frame as u32 % 7) * 101;
    let mut random = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f32 / 16777216.0
    };
    (0..count)
        .map(|i| {
            let x = random();
            let y = random();
            match layout {
                0 => Vec2::new(10000.0 + x * 850.0, 8000.0 + y * 850.0),
                1 => Vec2::new(
                    1000.0 + ((i % 8) % 4) as f32 * 7000.0 + x * 850.0,
                    900.0 + ((i % 8) / 4) as f32 * 14000.0 + y * 850.0,
                ),
                2 => Vec2::new(x * core::MAP_WIDTH, y * core::MAP_HEIGHT),
                _ => Vec2::new(
                    if i % 2 == 0 {
                        -255.0 + x * 250.0
                    } else {
                        core::MAP_WIDTH + 150.0 + x * 90.0
                    },
                    if i % 3 == 0 {
                        -250.0 + y * 200.0
                    } else {
                        core::MAP_HEIGHT + 180.0 + y * 60.0
                    },
                ),
            }
        })
        .collect()
}
fn run_field(grid: &mut CrowdDensityGrid, data: &[Vec2], tiled: bool) {
    grid.clear();
    grid.splat_positions(std::hint::black_box(data));
    if tiled {
        grid.compute_tiles();
    } else {
        grid.compute_blurred_gradients();
    }
    std::hint::black_box(&*grid);
}
fn assert_fields(a: &CrowdDensityGrid, b: &CrowdDensityGrid) {
    for (x, y) in [
        (&a.density, &b.density),
        (&a.blurred, &b.blurred),
        (&a.grad_x, &b.grad_x),
        (&a.grad_y, &b.grad_y),
        (&a.sat, &b.sat),
    ] {
        assert!(x.iter().zip(y).all(|(i, j)| i.to_bits() == j.to_bits()));
    }
}
fn main() {
    let mut base = CrowdDensityGrid::default();
    let mut cand = CrowdDensityGrid::default();
    for i in 0..120 {
        let count = [0, 1, 11, 600, 1000, 20000, 17][i % 7];
        let data = make_positions(count, i % 4, i);
        run_field(&mut base, &data, false);
        run_field(&mut cand, &data, true);
        assert_fields(&base, &cand);
    }
    println!("field parity: 120/120");
    for (layout, name) in [(0, "one"), (1, "eight"), (2, "uniform")] {
        for count in [600, 20000] {
            let frames: Vec<_> = (0..7).map(|i| make_positions(count, layout, i)).collect();
            let mut timed: [Vec<u128>; 2] = Default::default();
            for rep in 0..16 {
                for j in 0..2 {
                    let k = (j + rep) % 2;
                    let grid = if k == 0 { &mut base } else { &mut cand };
                    let start = std::time::Instant::now();
                    for frame in &frames {
                        run_field(grid, frame, k == 1);
                    }
                    let elapsed = start.elapsed().as_nanos() / frames.len() as u128;
                    if rep >= 2 {
                        timed[k].push(elapsed);
                    }
                }
            }
            for t in &mut timed {
                t.sort_unstable();
            }
            println!(
                "{name} {count} p50avg_us {:.2} {:.2}",
                timed[0][7] as f64 / 1000.,
                timed[1][7] as f64 / 1000.
            );
        }
    }
}
