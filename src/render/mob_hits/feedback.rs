//! Local impact accents and HP traces. The only position here is a draw anchor.
//! These types are owned by the interactive window, never by simulation entities.
use super::{HitPose, HitStore, MobHits};
use macroquad::prelude::*;

const HOLD: f32 = 0.140;
const DRAIN: f32 = 0.340;
const GLINT: f32 = 0.145;
const MINT: u32 = 0x3cc596;
const AMBER: u32 = 0xf5ad47;
const CORAL: u32 = 0xe7525b;
const CREAM: u32 = 0xffe4b4;
const INK: u32 = 0x171322;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum MeterId {
    Mob(usize, u8),
    Structure(usize, u8),
    Player(u8),
}

#[derive(Clone, Copy)]
pub(super) struct MeterTrack {
    seen: u32,
    max: f32,
    last: f32,
    from: f32,
    since: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Meter {
    pub target: f32,
    ghost: f32,
    // Positive is a gain and negative is a loss. Never encode an event type
    // (e.g. crit) from a change in HP; these are net observations.
    edge: f32,
}

fn fraction(hp: f32, max: f32) -> f32 {
    if max.is_finite() && max > 0. && hp.is_finite() {
        (hp / max).clamp(0., 1.)
    } else {
        0.
    }
}

impl Meter {
    fn steady(value: f32) -> Self {
        Self {
            target: value,
            ghost: value,
            edge: 0.,
        }
    }

    pub(crate) fn observe(store: Option<&HitStore>, id: MeterId, hp: f32, max: f32) -> Self {
        let target = fraction(hp, max);
        let Some(store) = store else {
            return Self::steady(target);
        };
        store.borrow_mut().meter(id, target, max)
    }

    fn color(self) -> u32 {
        if self.target <= 0.25 {
            CORAL
        } else if self.target <= 0.5 {
            AMBER
        } else {
            MINT
        }
    }

    /// In the world, health is never interpolated: only the *lost* interval
    /// fades down. Keep the team's original rim, size and text separate.
    pub(crate) fn draw(self, area: Rect, rim: Color) {
        let Rect { x, y, w, h } = area;
        draw_rectangle(x, y, w, h, Color::from_hex(INK));
        let edge = x + w * self.target;
        if self.ghost > self.target {
            draw_rectangle(
                edge,
                y,
                (self.ghost - self.target) * w,
                h,
                Color::from_hex(CREAM),
            );
        }
        if self.target > 0. {
            draw_rectangle(x, y, w * self.target, h, Color::from_hex(self.color()));
        }
        if self.edge != 0. && self.target > 0. {
            let gain = self.edge > 0.;
            let mut color = Color::from_hex(if gain { 0xadffdc } else { 0xfff4dc });
            color.a = self.edge.abs();
            let width = (w * self.target).min(if gain { 3. } else { 1.75 });
            draw_rectangle(edge - width, y, width, h, color);
        }
        draw_rectangle_lines(x, y, w, h, 1., rim);
    }

    pub(crate) fn impact(self) -> f32 {
        (-self.edge).max(0.)
    }
}

impl MobHits {
    pub(super) fn reclaim_meters(&mut self) {
        self.meters.retain(|_, tr| tr.seen == self.serial);
    }

    fn meter(&mut self, id: MeterId, target: f32, max: f32) -> Meter {
        if target <= 0. {
            self.meters.remove(&id);
            return Meter::steady(0.);
        }
        let fresh = MeterTrack {
            seen: self.serial,
            max,
            last: target,
            from: target,
            since: f64::NEG_INFINITY,
        };
        let tr = self.meters.entry(id).or_insert(fresh);
        if tr.seen.wrapping_add(1) != self.serial || tr.max != max {
            *tr = fresh;
            return Meter::steady(target);
        }
        tr.seen = self.serial;
        let mut age = (self.now - tr.since) as f32;
        if target != tr.last {
            // One envelope per burst. Frequent ticks cannot indefinitely
            // reset the hold time. Reversals immediately retire the old tail.
            let loss = target < tr.last;
            let was_loss = tr.from > tr.last;
            if age >= HOLD + DRAIN || loss != was_loss {
                tr.from = tr.last;
                tr.since = self.now;
                age = 0.;
            }
            tr.last = target;
        }
        if age >= HOLD + DRAIN {
            return Meter::steady(target);
        }
        let t = 1. - ((age - HOLD) / DRAIN).clamp(0., 1.);
        let delta = tr.from - target;
        let minimum = if matches!(id, MeterId::Player(_)) && delta > 0. { 0.68 } else { 0. };
        let strength = (delta.abs() * 10.).clamp(minimum, 1.);
        let edge = (1. - age / GLINT).clamp(0., 1.) * strength;
        Meter {
            target,
            ghost: (target + delta.max(0.) * t * t * (3. - 2. * t)).clamp(target, 1.),
            edge: if delta > 0. { -edge } else { edge },
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Glint {
    center: Vec2,
    size: Vec2,
    side: f32,
    life: f32,
    scale: f32,
}

// Fixed-size, per-frame storage. Draw only after all atlas submissions so
// an impact never splits the mob batch into texture/primitive/texture calls.
const LIMIT: usize = 16;
#[derive(Default)]
pub(crate) struct Accents {
    items: [Glint; LIMIT],
    count: usize,
}

impl Accents {
    #[inline]
    pub(crate) fn queue(&mut self, center: Vec2, size: Vec2, pose: HitPose, zoom: f32) {
        if self.count == LIMIT || pose.glint <= 0. {
            return;
        }
        // Cap coincident marks as well as total marks in large crowds.
        if self.items[..self.count]
            .iter()
            .any(|g| g.center.distance_squared(center) < 18. * 18.)
        {
            return;
        }
        self.items[self.count] = Glint {
            center,
            size,
            side: -pose.facing,
            life: pose.glint,
            scale: (0.92 / zoom).clamp(1., 1.90),
        };
        self.count += 1;
    }

    pub(crate) fn draw(&self) {
        for &g in &self.items[..self.count] {
            brass_scaled(g.center, g.size, g.side, g.life, g.scale);
        }
    }
}

/// A brass fan by the outer shoulder. Mirror its layout with the sprite, not
/// with a guessed attacker. Motion belongs to these shapes, not the target.
pub(crate) fn brass(center: Vec2, size: Vec2, side: f32, life: f32) {
    brass_scaled(center, size, side, life, 1.);
}

fn brass_scaled(center: Vec2, size: Vec2, side: f32, life: f32, scale: f32) {
    if life <= 0. {
        return;
    }
    let t = 1. - life;
    let k = (size.y / 36.).clamp(0.98, 1.4) * scale * 1.26;
    // The trailing shoulder leaves the staff, sword and face unobstructed.
    let origin = center + vec2(size.x * side * 0.36, -size.y * 0.16);
    let mut cream = Color::from_hex(0xfff3d7);
    let mut gold = Color::from_hex(0xffb44c);
    cream.a = life.sqrt() * 0.94;
    gold.a = life.sqrt() * 0.90;
    for (ray, len, tint) in [
        (vec2(0.32, -0.95), 5.5, gold),
        (vec2(0.84, -0.54), 8.0, cream),
        (vec2(0.99, 0.14), 5.0, gold),
    ] {
        let u = vec2(ray.x * side, ray.y);
        let at = origin + u * ((1. + 7. * t * (2. - t)) * k);
        let r = vec2(-u.y, u.x) * (k * (0.45 + 0.9 * life));
        let tip = at + u * (len * k * (0.4 + 0.6 * life));
        draw_triangle(at - r, at + r, tip, tint);
    }
    if life > 0.52 {
        let half = (life - 0.52) * k * 6.;
        let a = vec2(half, 0.);
        let b = vec2(0., 1.4 * half);
        draw_triangle(origin - a, origin - b, origin + a, cream);
        draw_triangle(origin - a, origin + b, origin + a, cream);
    }
}

// A death is often the very first hit. Keep just the last position,
// never the sprite, its owner or a simulation handle. A delayed client
// frame still gets its first contact beat at the next rendered frame.
pub(crate) struct Finish {
    pub pos: Vec2,
    size: f32,
    angle: f32,
    born: Option<f64>,
}

const CODA: f32 = 0.245;
impl MobHits {
    pub(crate) fn defeated(&mut self, pos: Vec2, radius: f32, id: usize) {
        if self.finishes.len() >= 32 || !pos.is_finite() || !radius.is_finite() {
            return;
        }
        if self.finishes.iter().any(|p| p.pos.distance_squared(pos) < 14. * 14.
            && p.born.is_none_or(|born| self.now-born < 0.055)) { return; }
        self.finishes.push(Finish {
            pos, size: (radius * 0.45 + 8.).clamp(11., 24.),
            angle: (id % 23) as f32 * 0.42, born: None,
        });
    }

    pub(super) fn advance_finishes(&mut self) {
        self.finishes.retain_mut(|p|
            self.now - *p.born.get_or_insert(self.now) < CODA as f64);
    }

    pub(crate) fn draw_finishes(&self, zoom: f32, onscreen: impl Fn(Vec2, f32) -> bool) {
        let mut remaining = 16;
        for p in self.finishes.iter().rev() {
            if !onscreen(p.pos, 96.) { continue; }
            let t = ((self.now - p.born.unwrap_or(self.now)) as f32 / CODA).clamp(0.,1.);
            let r = p.size * (0.91 / zoom).clamp(1.,1.95);
            let mut hot = Color::from_hex(0xffefc6);
            let mut brass = Color::from_hex(0xffa441);
            hot.a = (1.-t*t).min(0.94);
            brass.a = 1.-t;
            let out = t*(2.-t);
            // Five tapered fragments and a broken cream flash. No corpse,
            // area-of-effect circle, random numbers or camera displacement.
            for j in 0..5 {
                let u = Vec2::from_angle(p.angle + j as f32 * std::f32::consts::TAU / 5.);
                let tip = r * (1.0 + out * 0.82 + (j%2) as f32 * 0.25);
                let flank = vec2(-u.y,u.x)*r*(0.16 - 0.12*t);
                let origin = p.pos + u * (tip - r * (1.04 - t*0.96));
                let end = p.pos + u * tip;
                draw_triangle(origin - flank, end, origin + flank, if j%2==0 { hot } else { brass });
            }
            if t < 0.45 {
                let b = r * (0.45 - t);
                let verts = |v: Vec2| p.pos + v * b;
                draw_triangle(verts(-Vec2::X), verts(-Vec2::Y*1.45), verts(Vec2::X), hot);
                draw_triangle(verts(-Vec2::X), verts(Vec2::Y*1.45), verts(Vec2::X), hot);
            }
            remaining -= 1;
            if remaining == 0 {break;}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_has_true_front_delayed_loss_and_immediate_reversal() {
        let store = HitStore::default();
        let at = |time, hp, max| {
            store.borrow_mut().begin(time);
            Meter::observe(Some(&store), MeterId::Mob(7, 4), hp, max)
        };
        assert_eq!(at(0., 100., 100.), Meter::steady(1.));
        let hit = at(0.04, 50., 100.);
        assert_eq!((hit.target, hit.ghost, hit.color()), (0.50, 1., AMBER));
        assert!(hit.impact() > 0.);
        assert_eq!(at(0.16, 50., 100.).ghost, 1.);
        let trailing = at(0.35, 40., 100.);
        assert!(trailing.ghost > 0.40 && trailing.ghost < 1.);
        let gain = at(0.36, 70., 100.);
        assert_eq!((gain.target, gain.ghost, gain.color()), (0.70, 0.70, MINT));
        assert!(gain.edge > 0. && gain.impact() == 0.);
        assert_eq!(at(0.40, 25., 100.).color(), CORAL);
        assert_eq!(at(0.95, 25., 100.), Meter::steady(0.25));
        assert_eq!(at(1., 25., 200.), Meter::steady(0.125));
        assert_eq!(at(1.1, 0., 200.), Meter::steady(0.));
        assert_eq!(at(1.2, 5., 200.), Meter::steady(0.025));
    }

    #[test]
    fn meter_namespaces_gaps_and_reclamation() {
        let mut hits = MobHits::default();
        let mob = MeterId::Mob(1, 4);
        hits.begin(0.);
        hits.meter(mob, 1., 100.);
        hits.begin(0.1);
        assert_eq!(
            hits.meter(MeterId::Player(1), 0.45, 100.),
            Meter::steady(0.45)
        );
        assert_eq!(
            hits.meter(MeterId::Structure(1, 4), 0.54, 100.),
            Meter::steady(0.54)
        );
        hits.begin(0.2);
        assert_eq!(hits.meter(mob, 0.5, 100.), Meter::steady(0.5));
        for i in 1..512 {
            hits.begin(i as f64);
            hits.meter(MeterId::Mob(i, 8), 1., 100.);
        }
        assert!(hits.meters.len() <= 66);
        hits.reset();
        assert!(hits.meters.is_empty());
        assert_eq!(Meter::observe(None, mob, f32::NAN, 1.), Meter::steady(0.));
    }

    #[test]
    fn contact_budget_is_bounded_sparse_and_legible_when_zoomed_out() {
        let mut marks = Accents::default();
        let hit = HitPose::sample(0., 0.95, -1.);
        let size = Vec2::splat(32.);
        marks.queue(Vec2::ZERO, size, hit, 0.40);
        marks.queue(Vec2::ZERO, size, HitPose::sample(0., 0.60, 1.), 1.);
        assert_eq!(marks.count, 1);
        assert!(marks.items[0].scale > 1.);
        for _ in 0..200 {
            marks.queue(Vec2::ZERO, size, hit, 0.95);
        }
        assert_eq!(marks.count, 1);
        assert_eq!(marks.items[0].side, 1.);
        for i in 0..20000 {
            marks.queue(Vec2::X * (i as f32 * 20.), size, hit, 0.95);
        }
        assert_eq!(marks.count, LIMIT);
        assert!(HitPose::sample(0.17, 1., 1.).glint == 0.);
    }
}
