use crate::core::rand;
use serde::{Deserialize, Serialize};

/// Matrices are contiguous in memory and keep the nested row array used by model JSON.
#[derive(Clone, Debug)]
struct DenseWeights {
    columns: usize,
    data: Vec<f32>,
}

impl DenseWeights {
    fn random(rows: usize, columns: usize, scale: f32) -> Self {
        let data = (0..rows * columns)
            .map(|_| rand::gen_range(-scale, scale))
            .collect();
        Self { columns, data }
    }

    fn len(&self) -> usize {
        self.data.len() / self.columns.max(1)
    }

    fn has_shape(&self, rows: usize, columns: usize) -> bool {
        self.columns == columns && self.len() == rows
    }

    fn iter(&self) -> impl ExactSizeIterator<Item = &[f32]> {
        self.data.chunks_exact(self.columns.max(1))
    }

    fn iter_mut(&mut self) -> impl Iterator<Item = &mut [f32]> {
        self.data.chunks_exact_mut(self.columns.max(1))
    }

    fn expand_columns(&mut self, columns: usize) {
        let mut data = vec![0.0; self.len() * columns];
        for (target, row) in data.chunks_exact_mut(columns).zip(self.iter()) {
            target[..self.columns].copy_from_slice(row);
        }
        self.columns = columns;
        self.data = data;
    }

    fn resize_rows(&mut self, rows: usize) {
        self.data.resize(rows * self.columns, 0.0);
    }

    fn decay(&mut self, factor: f32) {
        for weight in &mut self.data {
            if weight.abs() > 1.5 {
                *weight *= factor;
            }
        }
    }
}

fn mutate_layer(weights: &mut DenseWeights, biases: &mut [f32], rate: f32, sigma: f32) {
    for parameter in weights.data.iter_mut().chain(biases) {
        if rand::gen_range(0.0, 1.0) < rate {
            *parameter += rand::gen_range(-sigma, sigma);
        }
    }
}

fn crossover_layer(
    weights: &mut DenseWeights,
    biases: &mut [f32],
    other_weights: &DenseWeights,
    other_biases: &[f32],
) {
    assert!(weights.has_shape(other_weights.len(), other_weights.columns));
    assert_eq!(biases.len(), weights.len());
    assert_eq!(other_biases.len(), weights.len());
    for (i, (row, other_row)) in weights.iter_mut().zip(other_weights.iter()).enumerate() {
        for (weight, &other_weight) in row.iter_mut().zip(other_row) {
            if rand::gen_range(0.0, 1.0) < 0.5 {
                *weight = other_weight;
            }
        }
        if rand::gen_range(0.0, 1.0) < 0.5 {
            biases[i] = other_biases[i];
        }
    }
}

impl Serialize for DenseWeights {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for DenseWeights {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let rows = Vec::<Vec<f32>>::deserialize(deserializer)?;
        let columns = rows.first().map_or(0, Vec::len);
        if (!rows.is_empty() && columns == 0) || rows.iter().any(|row| row.len() != columns) {
            return Err(serde::de::Error::custom("weight matrix must have nonempty, equally sized rows"));
        }
        let data = rows.into_iter().flatten().collect();
        Ok(Self { columns, data })
    }
}

// ============================================================================
// БОСС: 260 сенсоров -> 64 -> 48 -> 7 действий
// ============================================================================
pub const INPUT_SIZE: usize = 260;
pub const HIDDEN1_SIZE: usize = 64;
pub const HIDDEN2_SIZE: usize = 48;
pub const OUTPUT_SIZE: usize = 7;
pub const BOSS_DASH_BASE_COOLDOWN_SECONDS: f32 = 5.0;

// Семантика выходов Босса:
// [0..2]  направление движения (tanh)
// [2]     ходьба/стоп (sigmoid > 0.5) — только максимальная скорость или ноль
// [3]     триггер рывка (sigmoid > 0.5)
// [4..6]  направление рывка (tanh), при нулевом векторе используется направление движения
// [6]     намерение замереть / медитировать (sigmoid > 0.5)
pub const OUT_MOVE_X: usize = 0;
pub const OUT_MOVE_Y: usize = 1;
pub const OUT_MOVE_MAG: usize = 2;
pub const OUT_DASH: usize = 3;
pub const OUT_DASH_X: usize = 4;
pub const OUT_DASH_Y: usize = 5;
pub const OUT_REST: usize = 6;

/// Полносвязная глубокая нейронная сеть (Deep MLP)
/// Архитектура: 260 сенсорных входов -> 64 (Leaky ReLU) -> 48 (Leaky ReLU) -> 7 выходов.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NeuralNet {
    pub input_size: usize,
    pub hidden1_size: usize,
    pub hidden2_size: usize,
    pub output_size: usize,

    // Слой 1: 260 -> 64
    w1: DenseWeights,
    pub b1: Vec<f32>,

    // Слой 2: 64 -> 48
    w2: DenseWeights,
    pub b2: Vec<f32>,

    // Слой 3: 48 -> 7
    w3: DenseWeights,
    pub b3: Vec<f32>,
}

impl NeuralNet {
    #[cfg(feature = "state-observer")]
    pub(crate) fn observer_layers(&self) -> ([usize; 4], [(usize, &[f32], &[f32]); 3]) {
        let Self { input_size, hidden1_size, hidden2_size, output_size, w1, b1, w2, b2, w3, b3 } = self;
        let parts = |w: &DenseWeights| { let DenseWeights { columns, data } = w; (*columns, data.len()) };
        let (c1, _) = parts(w1);
        let (c2, _) = parts(w2);
        let (c3, _) = parts(w3);
        ([*input_size, *hidden1_size, *hidden2_size, *output_size], [
            (c1, &w1.data, b1),
            (c2, &w2.data, b2),
            (c3, &w3.data, b3),
        ])
    }
    /// Создаёт нейронную сеть с инициализацией весов по методу Хе (He / Kaiming init)
    pub fn new() -> Self {
        let scale1 = (2.0 / INPUT_SIZE as f32).sqrt();
        let scale2 = (2.0 / HIDDEN1_SIZE as f32).sqrt();
        let scale3 = (2.0 / HIDDEN2_SIZE as f32).sqrt();

        let w1 = DenseWeights::random(HIDDEN1_SIZE, INPUT_SIZE, scale1);
        let b1 = vec![0.0; HIDDEN1_SIZE];

        let w2 = DenseWeights::random(HIDDEN2_SIZE, HIDDEN1_SIZE, scale2);
        let b2 = vec![0.0; HIDDEN2_SIZE];

        let w3 = DenseWeights::random(OUTPUT_SIZE, HIDDEN2_SIZE, scale3);
        let b3 = vec![0.0; OUTPUT_SIZE];

        Self {
            input_size: INPUT_SIZE,
            hidden1_size: HIDDEN1_SIZE,
            hidden2_size: HIDDEN2_SIZE,
            output_size: OUTPUT_SIZE,
            w1,
            b1,
            w2,
            b2,
            w3,
            b3,
        }
    }

    /// Проверяет, что размеры матриц соответствуют текущей архитектуре.
    /// Нужно для безопасной загрузки старых/битых JSON-моделей.
    pub fn upgrade_input_schema(&mut self) -> bool {
        let old_input = self.input_size;
        let old_shape_ok = old_input > 0
            && old_input <= INPUT_SIZE
            && self.hidden1_size == HIDDEN1_SIZE
            && self.hidden2_size == HIDDEN2_SIZE
            && self.output_size == OUTPUT_SIZE
            && self.w1.has_shape(HIDDEN1_SIZE, old_input)
            && self.b1.len() == HIDDEN1_SIZE
            && self.w2.has_shape(HIDDEN2_SIZE, HIDDEN1_SIZE)
            && self.b2.len() == HIDDEN2_SIZE
            && self.w3.has_shape(OUTPUT_SIZE, HIDDEN2_SIZE)
            && self.b3.len() == OUTPUT_SIZE;
        if !old_shape_ok {
            return false;
        }

        if old_input < INPUT_SIZE {
            self.w1.expand_columns(INPUT_SIZE);
            self.input_size = INPUT_SIZE;
        }
        self.is_compatible()
    }

    pub fn is_compatible(&self) -> bool {
        self.input_size == INPUT_SIZE
            && self.hidden1_size == HIDDEN1_SIZE
            && self.hidden2_size == HIDDEN2_SIZE
            && self.output_size == OUTPUT_SIZE
            && self.w1.has_shape(HIDDEN1_SIZE, INPUT_SIZE)
            && self.b1.len() == HIDDEN1_SIZE
            && self.w2.has_shape(HIDDEN2_SIZE, HIDDEN1_SIZE)
            && self.b2.len() == HIDDEN2_SIZE
            && self.w3.has_shape(OUTPUT_SIZE, HIDDEN2_SIZE)
            && self.b3.len() == OUTPUT_SIZE
            && self
                .w1
                .data
                .iter()
                .chain(&self.w2.data)
                .chain(&self.w3.data)
                .all(|w| w.is_finite())
            && self
                .b1
                .iter()
                .chain(&self.b2)
                .chain(&self.b3)
                .all(|b| b.is_finite())
    }

    /// Прямой проход нейросети (Forward inference pass).
    /// Весовые строки непрерывны. Порядок операций сохраняет совместимость с предыдущими моделями.
    pub fn forward(&self, inputs: &[f32; INPUT_SIZE]) -> [f32; OUTPUT_SIZE] {
        // 1. Скрытый слой 1 (Linear + Leaky ReLU)
        let mut h1 = [0.0f32; HIDDEN1_SIZE];
        for (i, row) in self.w1.iter().enumerate() {
            let mut sum = self.b1[i];
            for (&w, &inp) in row.iter().zip(inputs.iter()) {
                sum += w * inp;
            }
            h1[i] = if sum > 0.0 { sum } else { 0.01 * sum };
        }

        // 2. Скрытый слой 2 (Linear + Leaky ReLU)
        let mut h2 = [0.0f32; HIDDEN2_SIZE];
        for (i, row) in self.w2.iter().enumerate() {
            let mut sum = self.b2[i];
            for (&w, &h) in row.iter().zip(h1.iter()) {
                sum += w * h;
            }
            h2[i] = if sum > 0.0 { sum } else { 0.01 * sum };
        }

        // 3. Выходной слой
        let mut out = [0.0f32; OUTPUT_SIZE];
        for (i, row) in self.w3.iter().enumerate() {
            let mut sum = self.b3[i];
            for (&w, &h) in row.iter().zip(h2.iter()) {
                sum += w * h;
            }
            out[i] = match i {
                OUT_MOVE_X | OUT_MOVE_Y | OUT_DASH_X | OUT_DASH_Y => sum.tanh(),
                _ => 1.0 / (1.0 + (-sum).exp()),
            };
        }

        out
    }

    /// Мутация синаптических весов для эволюции с масштабированием шума по слоям (Fan-in scaling).
    /// Защищает скрытые представления глубоких слоев от взрыва дисперсии.
    pub fn mutate(&mut self, rate: f32, sigma: f32) {
        let s1 = sigma * (48.0 / INPUT_SIZE as f32).sqrt();
        let s2 = sigma * (48.0 / HIDDEN1_SIZE as f32).sqrt();
        mutate_layer(&mut self.w1, &mut self.b1, rate, s1);
        mutate_layer(&mut self.w2, &mut self.b2, rate, s2);
        mutate_layer(&mut self.w3, &mut self.b3, rate, sigma);
    }

    /// L2 weight decay: тормозит «раздувание» крупных весов и насыщение tanh/sigmoid.
    /// Не трогает малые веса (|w| <= 1.5), сохраняя полезную тонкую структуру связей.
    pub fn decay(&mut self, factor: f32) {
        let k = (1.0 - factor).clamp(0.0, 1.0);
        self.w1.decay(k);
        self.w2.decay(k);
        self.w3.decay(k);
    }

    /// Генетический кроссовер весовых матриц двух нейросетей
    pub fn crossover(&self, other: &Self) -> Self {
        let mut child = self.clone();
        crossover_layer(&mut child.w1, &mut child.b1, &other.w1, &other.b1);
        crossover_layer(&mut child.w2, &mut child.b2, &other.w2, &other.b2);
        crossover_layer(&mut child.w3, &mut child.b3, &other.w3, &other.b3);
        child
    }

    /// Общее число параметров (синапсов) в мозге
    pub fn total_synapses(&self) -> usize {
        (INPUT_SIZE * HIDDEN1_SIZE + HIDDEN1_SIZE)
            + (HIDDEN1_SIZE * HIDDEN2_SIZE + HIDDEN2_SIZE)
            + (HIDDEN2_SIZE * OUTPUT_SIZE + OUTPUT_SIZE)
    }
}

// ============================================================================
// ДИРЕКТОР: 177 сенсоров -> 64 -> 48 -> три головы
// ============================================================================
pub const DIRECTOR_INPUT_SIZE: usize = 177;
pub const DIRECTOR_HIDDEN1_SIZE: usize = 64;
pub const DIRECTOR_HIDDEN2_SIZE: usize = 48;
pub const DIRECTOR_ECONOMY_HEAD_SIZE: usize = 20; // 0: Пас, 1..16: Тиры, 17: Ярость, 18: Панцирь, 19: Чумные споры
pub const DIRECTOR_ALTAR_HEAD_SIZE: usize = 19; // [0]: триггер, [1..2]: слот, [3..18]: тир алтаря
pub const DIRECTOR_SPAWN_HEAD_SIZE: usize = 8; // 8 секторов спавна вокруг Босса

/// Контекст для маски доступности и совместного бюджета действий Директора.
#[derive(Clone, Copy, Debug)]
pub struct DirectorActionContext {
    pub points: f32,
    pub total_points_spent: f32,
    pub altar_cooldown: f32,
    pub altar_cost: f32,
    pub altar_tier_cooldowns: [f32; 16],
    pub altar_tier_costs: [f32; 16],
    pub grade_fury: u32,
    pub grade_carapace: u32,
    pub grade_pestilence: u32,
    pub squad_cooldowns: [f32; 16],
    pub valid_altar_slots: [bool; 25],
}

#[derive(Clone, Debug)]
pub struct DirectorDecision {
    pub target_action: usize, // 0: Пас, 1..16: Отряд, 17: Ярость, 18: Панцирь, 19: Чумные споры
    pub should_build_altar: bool,
    pub altar_target_pos: glam::Vec2,
    pub altar_tier: u8,
    pub spawn_sector: usize, // 0..7 — сектор появления отряда вокруг Босса
}

/// Три головы Директора: экономика, алтарь и сектор спавна.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DirectorBrainNet {
    pub input_size: usize,
    pub hidden1_size: usize,
    pub hidden2_size: usize,

    // Слой 1: 177 -> 64
    w1: DenseWeights,
    pub b1: Vec<f32>,

    // Слой 2: 64 -> 48
    w2: DenseWeights,
    pub b2: Vec<f32>,

    // Голова 1: Единая Экономика (48 -> 20)
    w_econ: DenseWeights,
    pub b_econ: Vec<f32>,

    // Голова 2: Алтарь Крови (48 -> 19)
    w_altar: DenseWeights,
    pub b_altar: Vec<f32>,

    // Голова 3: Сектор спавна армии (48 -> 8)
    w_spawn: DenseWeights,
    pub b_spawn: Vec<f32>,
}

impl DirectorBrainNet {
    pub fn new() -> Self {
        let scale1 = (2.0 / DIRECTOR_INPUT_SIZE as f32).sqrt();
        let scale2 = (2.0 / DIRECTOR_HIDDEN1_SIZE as f32).sqrt();
        let scale_econ = (2.0 / DIRECTOR_HIDDEN2_SIZE as f32).sqrt();
        let scale_altar = (2.0 / DIRECTOR_HIDDEN2_SIZE as f32).sqrt();
        let scale_spawn = (2.0 / DIRECTOR_HIDDEN2_SIZE as f32).sqrt();

        let w1 = DenseWeights::random(DIRECTOR_HIDDEN1_SIZE, DIRECTOR_INPUT_SIZE, scale1);
        let b1 = vec![0.0; DIRECTOR_HIDDEN1_SIZE];

        let w2 = DenseWeights::random(DIRECTOR_HIDDEN2_SIZE, DIRECTOR_HIDDEN1_SIZE, scale2);
        let b2 = vec![0.0; DIRECTOR_HIDDEN2_SIZE];

        let w_econ = DenseWeights::random(DIRECTOR_ECONOMY_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE, scale_econ);
        let b_econ = vec![0.0; DIRECTOR_ECONOMY_HEAD_SIZE];

        let w_altar = DenseWeights::random(DIRECTOR_ALTAR_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE, scale_altar);
        let b_altar = vec![0.0; DIRECTOR_ALTAR_HEAD_SIZE];

        let w_spawn = DenseWeights::random(DIRECTOR_SPAWN_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE, scale_spawn);
        let b_spawn = vec![0.0; DIRECTOR_SPAWN_HEAD_SIZE];

        Self {
            input_size: DIRECTOR_INPUT_SIZE,
            hidden1_size: DIRECTOR_HIDDEN1_SIZE,
            hidden2_size: DIRECTOR_HIDDEN2_SIZE,
            w1,
            b1,
            w2,
            b2,
            w_econ,
            b_econ,
            w_altar,
            b_altar,
            w_spawn,
            b_spawn,
        }
    }

    /// Расширяет входной слой, сохраняя старые признаки и нулевые веса новых.
    pub fn upgrade_input_schema(&mut self) -> bool {
        let old_input = self.input_size;
        let old_shape_ok = old_input > 0
            && old_input <= DIRECTOR_INPUT_SIZE
            && self.hidden1_size == DIRECTOR_HIDDEN1_SIZE
            && self.hidden2_size == DIRECTOR_HIDDEN2_SIZE
            && self.w1.has_shape(DIRECTOR_HIDDEN1_SIZE, old_input)
            && self.b1.len() == DIRECTOR_HIDDEN1_SIZE
            && self.w2.has_shape(DIRECTOR_HIDDEN2_SIZE, DIRECTOR_HIDDEN1_SIZE)
            && self.b2.len() == DIRECTOR_HIDDEN2_SIZE
            && self.w_econ.has_shape(DIRECTOR_ECONOMY_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE)
            && self.b_econ.len() == DIRECTOR_ECONOMY_HEAD_SIZE
            && (self.w_altar.len() == 3 || self.w_altar.len() == DIRECTOR_ALTAR_HEAD_SIZE)
            && self.w_altar.columns == DIRECTOR_HIDDEN2_SIZE
            && (self.b_altar.len() == 3 || self.b_altar.len() == DIRECTOR_ALTAR_HEAD_SIZE)
            && self.w_spawn.has_shape(DIRECTOR_SPAWN_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE)
            && self.b_spawn.len() == DIRECTOR_SPAWN_HEAD_SIZE;
        if !old_shape_ok {
            return false;
        }

        if self.w_altar.len() == 3 {
            self.w_altar.resize_rows(DIRECTOR_ALTAR_HEAD_SIZE);
            self.b_altar.resize(DIRECTOR_ALTAR_HEAD_SIZE, 0.0);
        }

        if old_input < DIRECTOR_INPUT_SIZE {
            self.w1.expand_columns(DIRECTOR_INPUT_SIZE);
            self.input_size = DIRECTOR_INPUT_SIZE;
        }
        self.is_compatible()
    }

    pub fn is_compatible(&self) -> bool {
        self.input_size == DIRECTOR_INPUT_SIZE
            && self.hidden1_size == DIRECTOR_HIDDEN1_SIZE
            && self.hidden2_size == DIRECTOR_HIDDEN2_SIZE
            && self.w1.has_shape(DIRECTOR_HIDDEN1_SIZE, DIRECTOR_INPUT_SIZE)
            && self.b1.len() == DIRECTOR_HIDDEN1_SIZE
            && self.w2.has_shape(DIRECTOR_HIDDEN2_SIZE, DIRECTOR_HIDDEN1_SIZE)
            && self.b2.len() == DIRECTOR_HIDDEN2_SIZE
            && self.w_econ.has_shape(DIRECTOR_ECONOMY_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE)
            && self.b_econ.len() == DIRECTOR_ECONOMY_HEAD_SIZE
            && self.w_altar.has_shape(DIRECTOR_ALTAR_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE)
            && self.b_altar.len() == DIRECTOR_ALTAR_HEAD_SIZE
            && self.w_spawn.has_shape(DIRECTOR_SPAWN_HEAD_SIZE, DIRECTOR_HIDDEN2_SIZE)
            && self.b_spawn.len() == DIRECTOR_SPAWN_HEAD_SIZE
            && self
                .w1
                .data
                .iter()
                .chain(&self.w2.data)
                .chain(&self.w_econ.data)
                .chain(&self.w_altar.data)
                .chain(&self.w_spawn.data)
                .all(|w| w.is_finite())
            && self
                .b1
                .iter()
                .chain(&self.b2)
                .chain(&self.b_econ)
                .chain(&self.b_altar)
                .chain(&self.b_spawn)
                .all(|b| b.is_finite())
    }

    /// Позиция одного из 25 слотов сетки размещения алтарей.
    pub fn altar_slot_position(slot: usize) -> glam::Vec2 {
        const ALTAR_SLOTS: f32 = 5.0;
        const ALTAR_MARGIN: f32 = 60.0;
        let slot = slot.min(24);
        let slot_w = (crate::core::MAP_WIDTH - ALTAR_MARGIN * 2.0) / ALTAR_SLOTS;
        let slot_h = (crate::core::MAP_HEIGHT - ALTAR_MARGIN * 2.0) / ALTAR_SLOTS;
        let sx = (slot % 5) as f32;
        let sy = (slot / 5) as f32;
        crate::content::structures::snap_altar_to_grid(glam::Vec2::new(
            ALTAR_MARGIN + (sx + 0.5) * slot_w,
            ALTAR_MARGIN + (sy + 0.5) * slot_h,
        ))
    }

    /// Прямой проход с маской цены, разблокировки и общего бюджета алтаря.
    pub fn forward(
        &self,
        inputs: &[f32; DIRECTOR_INPUT_SIZE],
        ctx: &DirectorActionContext,
    ) -> DirectorDecision {
        // 1. Скрытый слой 1 (веса по строкам)
        let mut h1 = [0.0f32; DIRECTOR_HIDDEN1_SIZE];
        for (i, row) in self.w1.iter().enumerate() {
            let mut sum = self.b1[i];
            for (&w, &inp) in row.iter().zip(inputs.iter()) {
                sum += w * inp;
            }
            h1[i] = if sum > 0.0 { sum } else { 0.01 * sum };
        }

        // 2. Скрытый слой 2 (веса по строкам)
        let mut h2 = [0.0f32; DIRECTOR_HIDDEN2_SIZE];
        for (i, row) in self.w2.iter().enumerate() {
            let mut sum = self.b2[i];
            for (&w, &h) in row.iter().zip(h1.iter()) {
                sum += w * h;
            }
            h2[i] = if sum > 0.0 { sum } else { 0.01 * sum };
        }

        // 3. Голова алтаря: выбирает ближайший доступный слот, если желаемый занят.
        let mut altar_raw = [0.0f32; DIRECTOR_ALTAR_HEAD_SIZE];
        for (i, row) in self.w_altar.iter().enumerate() {
            let mut sum = self.b_altar[i];
            for (&w, &h) in row.iter().zip(h2.iter()) {
                sum += w * h;
            }
            altar_raw[i] = 1.0 / (1.0 + (-sum).exp());
        }

        // Маскирование недоступных тиров до argmax: выбираем лучший среди готовых и доступных по очкам
        let mut best_tier = None;
        let mut best_score = f32::NEG_INFINITY;
        for i in 0..16 {
            if ctx.altar_tier_cooldowns[i] > 0.0 { continue; }
            if ctx.points < ctx.altar_tier_costs[i] { continue; }
            let score = altar_raw[3 + i];
            if score > best_score {
                best_score = score;
                best_tier = Some(i);
            }
        }
        let altar_tier_index = best_tier.unwrap_or(0);
        let altar_tier = altar_tier_index as u8 + 1;
        let altar_ready = best_tier.is_some();
        let sx = (altar_raw[1] * 5.0).floor().clamp(0.0, 4.0) as usize;
        let sy = (altar_raw[2] * 5.0).floor().clamp(0.0, 4.0) as usize;
        let requested_slot = sy * 5 + sx;
        let requested_pos = Self::altar_slot_position(requested_slot);
        let target_slot = if ctx.valid_altar_slots[requested_slot] {
            Some(requested_slot)
        } else {
            ctx.valid_altar_slots
                .iter()
                .enumerate()
                .filter(|(_, valid)| **valid)
                .min_by(|(a, _), (b, _)| {
                    let da = Self::altar_slot_position(*a).distance_squared(requested_pos);
                    let db = Self::altar_slot_position(*b).distance_squared(requested_pos);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(slot, _)| slot)
        };
        let should_build_altar = altar_raw[0] > 0.5 && altar_ready && target_slot.is_some();
        let altar_target_pos = target_slot
            .map(Self::altar_slot_position)
            .unwrap_or(requested_pos);

        // 4. Голова экономики: маска учитывает остаток после одновременной постройки.
        let points_after_altar = if should_build_altar {
            (ctx.points - ctx.altar_tier_costs[altar_tier_index]).max(0.0)
        } else {
            ctx.points
        };
        let mut best_action = 0usize;
        let mut max_econ_logit = f32::NEG_INFINITY;

        for (i, row) in self.w_econ.iter().enumerate() {
            let allowed = match i {
                0 => true,
                1..=16 => {
                    let config = crate::content::mobs::get_squad_config(i as u8);
                    ctx.total_points_spent >= config.unlock_spent_threshold
                        && points_after_altar >= config.cost
                        && ctx.squad_cooldowns[i - 1] <= 0.0
                }
                17 => ctx.grade_fury < crate::ecs::world::MAX_DIRECTOR_GRADE && points_after_altar >= 100.0 * (ctx.grade_fury as f32 + 1.0),
                18 => ctx.grade_carapace < crate::ecs::world::MAX_DIRECTOR_GRADE && points_after_altar >= 120.0 * (ctx.grade_carapace as f32 + 1.0),
                19 => ctx.grade_pestilence < crate::ecs::world::MAX_DIRECTOR_GRADE && points_after_altar >= 150.0 * (ctx.grade_pestilence as f32 + 1.0),
                _ => false,
            };
            if !allowed {
                continue;
            }

            let mut sum = self.b_econ[i];
            for (&w, &h) in row.iter().zip(h2.iter()) {
                sum += w * h;
            }
            if sum > max_econ_logit {
                max_econ_logit = sum;
                best_action = i;
            }
        }

        // 5. Голова спавна: 8 секторов вокруг Босса (веса по строкам)
        let mut spawn_sector = 0usize;
        let mut best_spawn_logit = f32::NEG_INFINITY;
        for (i, row) in self.w_spawn.iter().enumerate() {
            let mut sum = self.b_spawn[i];
            for (&w, &h) in row.iter().zip(h2.iter()) {
                sum += w * h;
            }
            if sum > best_spawn_logit {
                best_spawn_logit = sum;
                spawn_sector = i;
            }
        }

        DirectorDecision {
            target_action: best_action,
            should_build_altar,
            altar_target_pos,
            altar_tier,
            spawn_sector,
        }
    }

    pub fn mutate(&mut self, rate: f32, sigma: f32) {
        let s1 = sigma * (48.0 / DIRECTOR_INPUT_SIZE as f32).sqrt();
        let s2 = sigma * (48.0 / DIRECTOR_HIDDEN1_SIZE as f32).sqrt();
        mutate_layer(&mut self.w1, &mut self.b1, rate, s1);
        mutate_layer(&mut self.w2, &mut self.b2, rate, s2);
        mutate_layer(&mut self.w_econ, &mut self.b_econ, rate, sigma);
        mutate_layer(&mut self.w_altar, &mut self.b_altar, rate, sigma);
        mutate_layer(&mut self.w_spawn, &mut self.b_spawn, rate, sigma);
    }

    pub fn decay(&mut self, factor: f32) {
        let k = (1.0 - factor).clamp(0.0, 1.0);
        for layer in [
            &mut self.w1,
            &mut self.w2,
            &mut self.w_econ,
            &mut self.w_altar,
            &mut self.w_spawn,
        ] {
            layer.decay(k);
        }
    }

    pub fn crossover(&self, other: &Self) -> Self {
        let mut child = self.clone();
        crossover_layer(&mut child.w1, &mut child.b1, &other.w1, &other.b1);
        crossover_layer(&mut child.w2, &mut child.b2, &other.w2, &other.b2);
        crossover_layer(&mut child.w_econ, &mut child.b_econ, &other.w_econ, &other.b_econ);
        crossover_layer(&mut child.w_altar, &mut child.b_altar, &other.w_altar, &other.b_altar);
        crossover_layer(&mut child.w_spawn, &mut child.b_spawn, &other.w_spawn, &other.b_spawn);
        child
    }

    pub fn total_synapses(&self) -> usize {
        (DIRECTOR_INPUT_SIZE * DIRECTOR_HIDDEN1_SIZE + DIRECTOR_HIDDEN1_SIZE)
            + (DIRECTOR_HIDDEN1_SIZE * DIRECTOR_HIDDEN2_SIZE + DIRECTOR_HIDDEN2_SIZE)
            + (DIRECTOR_HIDDEN2_SIZE * DIRECTOR_ECONOMY_HEAD_SIZE + DIRECTOR_ECONOMY_HEAD_SIZE)
            + (DIRECTOR_HIDDEN2_SIZE * DIRECTOR_ALTAR_HEAD_SIZE + DIRECTOR_ALTAR_HEAD_SIZE)
            + (DIRECTOR_HIDDEN2_SIZE * DIRECTOR_SPAWN_HEAD_SIZE + DIRECTOR_SPAWN_HEAD_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn stored_network(path: &str) -> Value {
        let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)).unwrap();
        let mut model: Value = serde_json::from_slice(&bytes).unwrap();
        model["neural_net"].take()
    }

    fn assert_wire_matrix(network: &Value, key: &str, weights: &DenseWeights) {
        let expected: Vec<Vec<f32>> = serde_json::from_value(network[key].clone()).unwrap();
        let serialized = serde_json::to_value(weights).unwrap();
        let actual: Vec<Vec<f32>> = serde_json::from_value(serialized).unwrap();
        assert_eq!(expected, actual, "nested row format for {key}");
        assert_eq!(weights.iter().flatten().copied().collect::<Vec<_>>(), weights.data);
    }

    #[test]
    fn archived_boss_network_keeps_rows_and_migrates_legacy_columns() {
        let archived = stored_network("models/archive_v8/boss_policy.json");
        let mut network: NeuralNet = serde_json::from_value(archived.clone()).unwrap();
        assert_eq!(network.input_size, 182);
        assert_wire_matrix(&archived, "w1", &network.w1);
        assert_wire_matrix(&archived, "w2", &network.w2);
        assert_wire_matrix(&archived, "w3", &network.w3);
        let original = network.w1.clone();

        assert!(network.upgrade_input_schema());
        for (new_row, old_row) in network.w1.iter().zip(original.iter()) {
            assert_eq!(&new_row[..182], old_row);
            assert!(new_row[182..].iter().all(|&weight| weight == 0.0));
        }
        assert!(network.forward(&[0.5; INPUT_SIZE]).iter().all(|v| v.is_finite()));
    }

    #[test]
    fn archived_director_network_keeps_rows_and_migrates_legacy_altar_head() {
        let mut archived = stored_network("models/archive_v8/director_policy.json");
        for key in ["w_altar", "b_altar"] {
            archived[key].as_array_mut().unwrap().truncate(3);
        }
        let mut network: DirectorBrainNet = serde_json::from_value(archived.clone()).unwrap();
        for (key, weights) in [
            ("w1", &network.w1), ("w2", &network.w2), ("w_econ", &network.w_econ),
            ("w_altar", &network.w_altar), ("w_spawn", &network.w_spawn),
        ] {
            assert_wire_matrix(&archived, key, weights);
        }
        let original = network.w_altar.clone();

        assert!(network.upgrade_input_schema());
        for (new_row, old_row) in network.w_altar.iter().zip(original.iter()) {
            assert_eq!(new_row, old_row);
        }
        assert!(network.w_altar.iter().skip(3).flatten().all(|&weight| weight == 0.0));
        assert!(network.b_altar[3..].iter().all(|&bias| bias == 0.0));
    }

    #[test]
    fn ragged_weight_matrix_is_rejected_before_inference() {
        assert!(serde_json::from_str::<DenseWeights>("[[0.5], [0.1, 0.2]]").is_err());
    }
}
