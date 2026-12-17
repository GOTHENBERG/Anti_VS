use glam::Vec2;
#[cfg(feature = "allocation-profile")]
use crate::audit_timing::{Section, scope};
use crate::core::spatial_grid::{SpatialGrid, CELL_SIZE};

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
        let density = &self.density;
        let edge = |cx: usize, cy: usize| {
            let mut sum = 0.0f32;
            let mut count = 0.0f32;
            for ny in cy.saturating_sub(1)..=(cy + 1).min(rows - 1) {
                for nx in cx.saturating_sub(1)..=(cx + 1).min(cols - 1) {
                    sum += density[ny * cols + nx];
                    count += 1.0;
                }
            }
            sum / count
        };
        let interior_min = min_x.max(1);
        let interior_max = max_x.min(cols.saturating_sub(2));
        for cy in min_y..=max_y {
            let row = cy * cols;
            let out = &mut self.blurred[row..row + cols];
            if cy == 0 || cy == rows - 1 || interior_min > interior_max {
                for cx in min_x..=max_x {
                    out[cx] = edge(cx, cy);
                }
                continue;
            }

            if min_x == 0 {
                out[0] = edge(0, cy);
            }
            if max_x == cols - 1 {
                out[max_x] = edge(max_x, cy);
            }
            let start = interior_min - 1;
            let stop = interior_max + 2;
            let top = density[row - cols + start..row - cols + stop].windows(3);
            let middle = density[row + start..row + stop].windows(3);
            let bottom = density[row + cols + start..row + cols + stop].windows(3);
            let outputs = out[interior_min..=interior_max].iter_mut();
            for (((a, b), c), cell) in top.zip(middle).zip(bottom).zip(outputs) {
                // Preserve left-to-right row-major f32 additions and division, not
                // separated row sums or reciprocal multiplication.
                let mut sum = 0.0f32;
                sum += a[0];
                sum += a[1];
                sum += a[2];
                sum += b[0];
                sum += b[1];
                sum += b[2];
                sum += c[0];
                sum += c[1];
                sum += c[2];
                *cell = sum / 9.0;
            }
        }

        // 2. Центральные разности для расчета градиента nabla rho
        for cy in min_y..=max_y {
            let row_cy = cy * cols;
            for cx in min_x..=max_x {
                let idx = row_cy + cx;
                let left = if cx > 0 { self.blurred[idx - 1] } else { self.blurred[idx] };
                let right = if cx + 1 < cols { self.blurred[idx + 1] } else { self.blurred[idx] };
                let down = if cy > 0 { self.blurred[idx - cols] } else { self.blurred[idx] };
                let up = if cy + 1 < rows { self.blurred[idx + cols] } else { self.blurred[idx] };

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

    /// Мировые координаты центра ячейки (cx, cy).
    #[inline(always)]
    pub fn cell_center(&self, cx: usize, cy: usize) -> Vec2 {
        Vec2::new(
            (cx as f32 + 0.5) * self.cell_size - self.cell_size * 2.0,
            (cy as f32 + 0.5) * self.cell_size - self.cell_size * 2.0,
        )
    }

    /// Сумма плотностей в произвольном прямоугольнике ячеек [min_cx..=max_cx, min_cy..=max_cy] за O(1) (4 чтения).
    #[inline(always)]
    pub fn query_sat_rect(&self, min_cx: usize, min_cy: usize, max_cx: usize, max_cy: usize) -> f32 {
        if self.cols == 0 || self.rows == 0 || min_cx > max_cx || min_cy > max_cy {
            return 0.0;
        }
        let x1 = max_cx.min(self.cols - 1);
        let y1 = max_cy.min(self.rows - 1);
        if min_cx > x1 || min_cy > y1 {
            return 0.0;
        }
        let total = self.sat[y1 * self.cols + x1];
        let top = if min_cy > 0 { self.sat[(min_cy - 1) * self.cols + x1] } else { 0.0 };
        let left = if min_cx > 0 { self.sat[y1 * self.cols + (min_cx - 1)] } else { 0.0 };
        let top_left = if min_cx > 0 && min_cy > 0 {
            self.sat[(min_cy - 1) * self.cols + (min_cx - 1)]
        } else {
            0.0
        };
        (total - top - left + top_left).max(0.0)
    }

    /// Находит ячейку с максимальным двухступенчатым KDE-откликом в пределах `max_range` от `boss_pos`
    /// с помощью кэшированной за кадр таблицы SAT (0 аллокаций, O(1) на ячейку).
    pub fn find_peak_density_cell(
        &self,
        boss_pos: Vec2,
        max_range: f32,
        aoe_radius: f32,
    ) -> Option<(Vec2, usize, usize)> {
        if self.active_indices.is_empty() || self.cols == 0 || self.rows == 0 {
            return None;
        }

        let offset = self.cell_size * 2.0;
        let inv_h = 1.0 / self.cell_size;
        let min_cx = (((boss_pos.x + offset - max_range) * inv_h).floor().max(0.0) as usize).min(self.cols - 1);
        let max_cx = (((boss_pos.x + offset + max_range) * inv_h).floor().max(0.0) as usize).min(self.cols - 1);
        let min_cy = (((boss_pos.y + offset - max_range) * inv_h).floor().max(0.0) as usize).min(self.rows - 1);
        let max_cy = (((boss_pos.y + offset + max_range) * inv_h).floor().max(0.0) as usize).min(self.rows - 1);

        let r_inner = ((aoe_radius * 0.45) * inv_h).floor().max(0.0) as usize;
        let r_outer = (aoe_radius * inv_h).round().max(1.0) as usize;
        let max_dist_pad = max_range + self.cell_size * 0.5;
        let max_dist_pad_sq = max_dist_pad * max_dist_pad;
        let max_range_safe = max_range.max(1.0);

        let mut best_score = 0.0f32;
        let mut best_cell = None;

        for cy in min_cy..=max_cy {
            for cx in min_cx..=max_cx {
                let c_pos = self.cell_center(cx, cy);
                let dist_sq = c_pos.distance_squared(boss_pos);
                if dist_sq > max_dist_pad_sq {
                    continue;
                }

                let inner_sum = self.query_sat_rect(
                    cx.saturating_sub(r_inner),
                    cy.saturating_sub(r_inner),
                    cx + r_inner,
                    cy + r_inner,
                );
                let outer_sum = self.query_sat_rect(
                    cx.saturating_sub(r_outer),
                    cy.saturating_sub(r_outer),
                    cx + r_outer,
                    cy + r_outer,
                );

                if outer_sum <= 0.0 {
                    continue;
                }

                let dist = dist_sq.sqrt().min(max_range_safe);
                let prox_weight = 1.0 + (max_range_safe - dist) / max_range_safe;
                let score = (2.0 * inner_sum + outer_sum) * prox_weight;
                if score > best_score {
                    best_score = score;
                    best_cell = Some((c_pos, cx, cy));
                }
            }
        }

        best_cell
    }

    /// Сэмплирование градиента плотности в произвольной точке мира за O(1)
    #[inline(always)]
    pub fn sample_gradient(&self, pos: Vec2) -> Vec2 {
        if let Some((cx, cy)) = self.cell_coords(pos) {
            let idx = cy * self.cols + cx;
            Vec2::new(self.grad_x[idx], self.grad_y[idx])
        } else {
            Vec2::ZERO
        }
    }

    /// Локальная плотность в точке
    #[inline(always)]
    pub fn sample_density(&self, pos: Vec2) -> f32 {
        if let Some((cx, cy)) = self.cell_coords(pos) {
            let idx = cy * self.cols + cx;
            self.density[idx]
        } else {
            0.0
        }
    }

    /// Расчет объединенного вектора движения: Вектор Цели (Macro) + Давление толпы (Repulsion)
    #[inline(always)]
    pub fn compute_steering(
        &self,
        mob_pos: Vec2,
        goal_dir: Vec2,
        mob_speed: f32,
    ) -> Vec2 {
        let grad = self.sample_gradient(mob_pos);
        let grad_len_sq = grad.length_squared();

        // Если в ячейке есть градиент толпы — выдавливаем моба в сторону меньшей плотности
        if grad_len_sq > 0.005 {
            let repel_dir = -grad.normalize_or_zero();
            let combined = goal_dir + repel_dir * CROWD_PRESSURE_WEIGHT;
            combined.normalize_or_zero() * mob_speed
        } else {
            goal_dir * mob_speed
        }
    }

    /// Микро-отталкивание (Micro-Separation) от ближайшего соседа в той же ячейке.
    /// Ищет минимальное расстояние среди кандидатов ячейки и отталкивает строго от ближайшего.
    #[inline(always)]
    pub fn micro_separate_same_cell(
        mob_idx: usize,
        mob_pos: &mut Vec2,
        all_positions: &[Vec2],
        grid: &SpatialGrid,
        min_dist: f32,
    ) {
        if let Some((cx, cy)) = grid.get_cell_coords(*mob_pos) {
            let min_dist_sq = min_dist * min_dist;
            let mut closest_diff = Vec2::ZERO;
            let mut best_dist_sq = min_dist_sq;
            let mut found = false;
            let mut checks = 0;

            grid.for_each_in_cell(cx, cy, |other_idx| {
                if other_idx != mob_idx {
                    if let Some(&other_pos) = all_positions.get(other_idx) {
                        let diff = *mob_pos - other_pos;
                        let dist_sq = diff.length_squared();
                        if dist_sq < best_dist_sq && dist_sq > 0.0001 {
                            best_dist_sq = dist_sq;
                            closest_diff = diff;
                            found = true;
                        }
                    }
                    checks += 1;
                }
                checks < 6 // Сканируем до 6 кандидатов ячейки для надежного нахождения ближайшего
            });

            if found {
                let dist = best_dist_sq.sqrt();
                let push = (closest_diff / dist) * (min_dist - dist) * 0.5;
                *mob_pos += push;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_blur_and_gradients(grid: &CrowdDensityGrid) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let mut blurred = grid.blurred.clone();
        let mut x_gradient = grid.grad_x.clone();
        let mut y_gradient = grid.grad_y.clone();
        if !grid.is_active() {
            return (blurred, x_gradient, y_gradient);
        }
        let cols = grid.cols;
        let rows = grid.rows;
        let x_range = grid.min_active_cx.saturating_sub(2)..=(grid.max_active_cx + 2).min(cols - 1);
        let y_range = grid.min_active_cy.saturating_sub(2)..=(grid.max_active_cy + 2).min(rows - 1);
        for y in y_range.clone() {
            for x in x_range.clone() {
                let mut sum = 0.0f32;
                let mut count = 0.0f32;
                for ny in y.saturating_sub(1)..=(y + 1).min(rows - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                        sum += grid.density[ny * cols + nx];
                        count += 1.0;
                    }
                }
                blurred[y * cols + x] = sum / count;
            }
        }
        for y in y_range {
            for x in x_range.clone() {
                let left = blurred[y * cols + x.saturating_sub(1)];
                let right = blurred[y * cols + (x + 1).min(cols - 1)];
                let down = blurred[y.saturating_sub(1) * cols + x];
                let up = blurred[(y + 1).min(rows - 1) * cols + x];
                x_gradient[y * cols + x] = (right - left) * 0.5;
                y_gradient[y * cols + x] = (up - down) * 0.5;
            }
        }
        (blurred, x_gradient, y_gradient)
    }

    #[test]
    fn crowd_stencil_preserves_bits_at_borders_and_after_reclear() {
        let mut grid = CrowdDensityGrid::new(16.0 * CELL_SIZE, 11.0 * CELL_SIZE);
        let cols = grid.cols;
        let rows = grid.rows;
        let caps = |g: &CrowdDensityGrid| {
            [g.density.capacity(), g.blurred.capacity(), g.grad_x.capacity(), g.grad_y.capacity(),
                g.sat.capacity(), g.active_indices.capacity()]
        };
        let initial_caps = caps(&grid);
        let step = |grid: &mut CrowdDensityGrid| {
            let (blur, dx, dy) = reference_blur_and_gradients(grid);
            let mut reference = grid.clone();
            reference.grad_x.clone_from(&dx);
            reference.grad_y.clone_from(&dy);
            grid.compute_blurred_gradients();
            for (name, actual, expected) in [
                ("blur", &grid.blurred, &blur), ("dx", &grid.grad_x, &dx), ("dy", &grid.grad_y, &dy),
            ] {
                for (i, (&a, &b)) in actual.iter().zip(expected).enumerate() {
                    assert_eq!(a.to_bits(), b.to_bits(), "{name} cell ({}, {})", i % cols, i / cols);
                }
            }
            for y in 0..rows {
                for x in 0..cols {
                    let at = grid.cell_center(x, y);
                    let current = grid.compute_steering(at, Vec2::Y, 90.0);
                    let expected = reference.compute_steering(at, Vec2::Y, 90.0);
                    assert_eq!([current.x.to_bits(), current.y.to_bits()],
                               [expected.x.to_bits(), expected.y.to_bits()], "steering ({x}, {y})");
                }
            }
            assert_eq!(caps(grid), initial_caps);
        };
        step(&mut grid); // Empty input.
        for scene in [
            vec![(6, 6), (7, 6), (8, 6), (8, 7), (7, 8)],
            vec![(2, 2), (3, 2), (cols - 3, rows - 3)], // Physical map/padding boundary.
            vec![(0, 0), (1, 0), (0, 1), (cols - 1, 0), (0, rows - 1), (cols - 1, rows - 1)],
            vec![(cols - 1, rows / 2)], // Only one edge of the padded allocation.
        ] {
            grid.clear();
            step(&mut grid);
            for (i, (x, y)) in scene.into_iter().enumerate() {
                let pos = grid.cell_center(x, y);
                assert_eq!(grid.cell_coords(pos), Some((x, y)));
                for _ in 0..=i {
                    grid.splat_positions(&[pos]);
                }
            }
            if grid.min_active_cx == 6 {
                // Keep this a unit oracle for rounding rather than spawning 16m mobs.
                // In centre stencil order the big add precedes several low increments.
                grid.density[6 * cols + 6] = 16_777_216.0;
            }
            step(&mut grid);
            step(&mut grid); // Response with no re-clear: same retained halo semantics.
        }
    }

    #[test]
    fn test_continuum_crowds_density_and_gradient() {
        let mut grid = CrowdDensityGrid::new(25920.0, 17280.0);
        let center = Vec2::new(10000.0, 8000.0);

        // Создаем плотный кластер из 10 мобов в одной ячейке
        let mut cluster = Vec::new();
        for _ in 0..10 {
            cluster.push(center + Vec2::new(2.0, 2.0));
        }

        grid.splat_positions(&cluster);
        grid.compute_blurred_gradients();

        let density_at_center = grid.sample_density(center);
        assert!(density_at_center >= 10.0, "Плотность должна быть >= 10");

        // Проверяем вектор движения в СОСЕДНЕЙ ячейке (где градиент строго не равен 0 из-за падения плотности)
        let mob_pos = center + Vec2::new(CELL_SIZE, 0.0);
        let grad = grid.sample_gradient(mob_pos);
        assert!(grad.x < -0.1, "Градиент плотности справа от кластера обязан быть отрицательным! grad: {:?}", grad);

        // Цель направлена строго вниз (y = 1, x = 0).
        // Из-за отталкивания от кластера слева итоговый вектор ОБЯЗАН отклониться вправо (x > 0)!
        let goal_dir = Vec2::new(0.0, 1.0);
        let steering = grid.compute_steering(mob_pos, goal_dir, 100.0);

        assert!(steering.x > 5.0, "Вектор движения обязан отклоняться вправо от кластера! steering: {:?}", steering);
        assert!(steering.y > 0.0, "Составляющая цели должна сохраняться");
        assert!((steering.length() - 100.0).abs() < 1e-3);
    }

    #[test]
    fn test_crowd_anti_stacking_under_high_density() {
        let mut grid = SpatialGrid::new(25920.0, 17280.0);
        let center = Vec2::new(10000.0, 8000.0);

        // Спавним 10 мобов почти в одной точке
        let mut positions = vec![
            center + Vec2::new(0.0, 0.0),
            center + Vec2::new(1.0, 0.5),
            center + Vec2::new(-0.5, 1.0),
            center + Vec2::new(1.5, -0.5),
            center + Vec2::new(-1.0, -1.0),
        ];

        for (i, &p) in positions.iter().enumerate() {
            grid.insert(i, p);
        }

        let initial_dist = positions[0].distance(positions[1]);
        assert!(initial_dist < 2.0);

        // Прогоняем микро-отталкивание
        let old_pos = positions.clone();
        for (i, pos) in positions.iter_mut().enumerate() {
            CrowdDensityGrid::micro_separate_same_cell(i, pos, &old_pos, &grid, 20.0);
        }

        let new_dist = positions[0].distance(positions[1]);
        assert!(new_dist > initial_dist, "Мобы должны оттолкнуться друг от друга!");
    }

    #[test]
    fn test_halo_cleanup_no_ghost_data_between_frames() {
        let mut grid = CrowdDensityGrid::new(25920.0, 17280.0);
        let pos_frame1 = Vec2::new(10000.0, 8000.0);

        // Кадр 1: мобы в точке 1
        grid.splat_positions(&[pos_frame1; 5]);
        grid.compute_blurred_gradients();

        assert!(grid.sample_density(pos_frame1) > 0.0);

        // Кадр 2: очищаем и мобы переместились в точку 2
        grid.clear();
        assert_eq!(grid.sample_density(pos_frame1), 0.0);
        let grad = grid.sample_gradient(pos_frame1);
        assert_eq!(grad, Vec2::ZERO, "Градиент в старой точке после clear обязан быть строго ZERO!");

        let pos_frame2 = Vec2::new(12000.0, 9000.0);
        grid.splat_positions(&[pos_frame2; 5]);
        grid.compute_blurred_gradients();

        // Проверяем, что в точке 1 не появилось никакого призрачного градиента
        assert_eq!(grid.sample_gradient(pos_frame1), Vec2::ZERO);
        assert!(grid.sample_density(pos_frame2) > 0.0);
    }

    #[test]
    fn test_sat_exact_rect_sum_and_peak_cluster_detection() {
        let mut grid = CrowdDensityGrid::new(25920.0, 17280.0);
        let boss_pos = Vec2::new(10000.0, 8000.0);
        let small_cluster = Vec2::new(9800.0, 8000.0); // 3 моба
        let big_cluster = Vec2::new(10280.0, 8150.0);  // 25 мобов

        let mut mobs = vec![small_cluster; 3];
        mobs.extend(vec![big_cluster; 25]);

        grid.splat_positions(&mobs);
        grid.compute_blurred_gradients();

        let (bx, by) = grid.cell_coords(big_cluster).unwrap();
        let (sx, sy) = grid.cell_coords(small_cluster).unwrap();
        assert!((grid.query_sat_rect(bx, by, bx, by) - 25.0).abs() < 1e-4);
        assert!((grid.query_sat_rect(sx, sy, sx, sy) - 3.0).abs() < 1e-4);

        // Общий прямоугольник, охватывающий оба кластера, обязан дать ровно 28
        let sum_all = grid.query_sat_rect(sx.min(bx), sy.min(by), sx.max(bx), sy.max(by));
        assert!((sum_all - 28.0).abs() < 1e-4);

        let peak = grid.find_peak_density_cell(boss_pos, 450.0, 130.0).expect("Peak must be found");
        assert!(peak.0.distance(big_cluster) < CELL_SIZE, "Peak must lock onto the 25-mob cluster, got {:?}", peak);
    }
}

#[cfg(feature = "state-observer")]
impl CrowdDensityGrid {
    pub(crate) fn observer_logical_parts(&self) -> (&[usize], usize, usize, usize, usize, [&[f32]; 5]) {
        (&self.active_indices, self.min_active_cx, self.max_active_cx, self.min_active_cy, self.max_active_cy,
         [&self.density, &self.blurred, &self.grad_x, &self.grad_y, &self.sat])
    }
}
