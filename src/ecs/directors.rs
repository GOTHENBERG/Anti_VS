use super::world::DirectorState;

super::table::packed_table! {
    DirectorTable, DirectorState, DirectorRef, DirectorMut, DirectorIterMut {
        copy {
            id: u8,
            points: f32,
            income_rate: f32,
            total_points_spent: f32,
            income_timer: f32,
            squad_cooldowns: [f32; 16],
            altar_cooldown: f32,
            altar_max_cooldown: f32,
            altar_tier_cooldowns: [f32; 15],
            wall_cooldown: f32,
            wall_max_cooldown: f32,
            time_since_last_spawn: f32,
            total_mobs_spawned: usize,
            mob_page: u8,           // 0 = Тиры 1-8 (Базовая Орда), 1 = Тиры 9-16 (Высший Легион),
            grade_fury: u32,        // [F] Ярость: +12% урон,
            grade_carapace: u32,    // [G] Панцирь: +2.5 броня,
            grade_pestilence: u32,
            hero_cooldown: f32,
            hero_max_cooldown: f32,
        }
        borrow {
        }
    }
}

impl DirectorRef<'_> {
    pub fn altar_cooldown_for_tier(&self, tier: u8) -> f32 {
        if tier <= 1 {
            self.altar_cooldown
        } else {
            self.altar_tier_cooldowns[(tier.clamp(2, 16) - 2) as usize]
        }
    }
}

impl DirectorMut<'_> {
    pub fn spend_points(&mut self, cost: f32) -> bool {
        if *self.points >= cost {
            *self.points -= cost;
            *self.total_points_spent += cost;
            // Spend to Grow: сбалансированная формула прироста дохода (+2% от стоимости покупки)
            *self.income_rate += cost * 0.02;
            true
        } else {
            false
        }
    }

    pub fn set_altar_cooldown_for_tier(&mut self, tier: u8, seconds: f32) {
        if tier <= 1 {
            *self.altar_cooldown = seconds;
            *self.altar_max_cooldown = seconds;
        } else {
            self.altar_tier_cooldowns[(tier.clamp(2, 16) - 2) as usize] = seconds;
        }
    }
    pub fn altar_cooldown_for_tier(&self, tier: u8) -> f32 {
        self.as_ref().altar_cooldown_for_tier(tier)
    }
}
