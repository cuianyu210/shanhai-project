//! Hand nodes, fan layout and deal/discard flights. No combat mutation.
use crate::{card_view::CardFace, cards::CardKind, combat::*, ui_common::ignore_mouse};
use godot::{
    classes::{Control, Line2D, Node2D, PackedScene},
    prelude::*,
};

const CARD_DEAL_DURATION: f32 = 0.34;
const CARD_DEAL_STAGGER: f32 = 0.12;
const CARD_DEAL_START_SCALE: f32 = 0.26;

pub(crate) struct CardView {
    pub(crate) id: u64,
    pub(crate) node: Gd<Control>,
    deal: Option<CardDeal>,
    face: CardFace,
}
#[derive(Clone, Copy)]
struct CardDeal {
    start: Vector2,
    elapsed: f32,
    delay: f32,
}
pub(crate) struct CardFlight {
    pub(crate) node: Gd<Control>,
    start: Vector2,
    age: f32,
}
pub(crate) struct Press {
    pub(crate) id: u64,
    pub(crate) origin: Vector2,
    pub(crate) grab: Vector2,
    pub(crate) moved: bool,
}

pub(crate) struct HandUi {
    pub anchor: Gd<Control>,
    pub cards: Vec<CardView>,
    pub flights: Vec<CardFlight>,
    card_scene: Gd<PackedScene>,
}
pub(crate) struct HandLayout<'a> {
    pub held: Option<&'a Press>,
    pub hover: Option<u64>,
    pub cursor: Vector2,
    pub overlay_open: bool,
    pub pile_open: bool,
    pub rejected: Option<(u64, f32)>,
    pub elapsed: f32,
}
impl HandUi {
    pub(crate) fn is_landed(&self, id: u64) -> bool {
        self.cards.iter().any(|c| c.id == id && c.deal.is_none())
    }
    pub fn new(anchor: Gd<Control>) -> Self {
        Self {
            anchor,
            cards: vec![],
            flights: vec![],
            card_scene: load("res://scenes/cards/card.tscn"),
        }
    }
    pub fn hit_card(&self, pointer: Vector2) -> Option<u64> {
        self.cards
            .iter()
            .filter(|c| c.deal.is_none() && c.node.is_visible_in_tree())
            .filter(|c| {
                let local = (pointer - c.node.get_position()).rotated(-c.node.get_rotation())
                    / c.node.get_scale();
                local.x.abs() <= 150.0 && local.y.abs() <= 211.0
            })
            .max_by_key(|c| c.node.get_z_index())
            .map(|c| c.id)
    }
    pub fn reconcile(
        &mut self,
        battle: &DemoCombat,
        s: &DemoSnapshot,
        deal_start: Vector2,
    ) -> Vec<(u64, CardKind)> {
        let mut created = Vec::new();
        let hand_ids = &s.zones.hand;
        self.cards.retain_mut(|c| {
            if hand_ids.contains(&c.id) {
                true
            } else {
                c.node
                    .get_node_as::<Control>("CardContainer/PlayableGlow")
                    .hide();
                c.node.set_z_index(55);
                self.flights.push(CardFlight {
                    start: c.node.get_position(),
                    node: c.node.clone(),
                    age: 0.0,
                });
                false
            }
        });
        let mut new_card_index = 0;
        for id in hand_ids {
            if self.cards.iter().any(|c| c.id == *id) {
                continue;
            }
            let kind = battle.card_kind(*id).unwrap();
            let mut card = self.card_scene.instantiate_as::<Control>();
            card.set_name(&format!("HandCard{id}"));
            ignore_mouse(&card.clone().upcast());
            let face = CardFace::new(&mut card, battle, kind);
            card.set_position(deal_start);
            card.set_scale(Vector2::splat(CARD_DEAL_START_SCALE));
            card.hide();
            let mut mark = Line2D::new_alloc();
            mark.set_name("RejectedMark");
            mark.set_width(5.);
            mark.set_default_color(Color::from_rgb(1., 0.45, 0.5));
            mark.set_position(Vector2::new(115., -175.));
            mark.set_points(&PackedVector2Array::from(&[
                Vector2::new(-10., -10.),
                Vector2::new(10., 10.),
                Vector2::ZERO,
                Vector2::new(10., -10.),
                Vector2::new(-10., 10.),
            ]));
            mark.hide();
            card.add_child(&mark);
            let mut tutorial_outline = Node2D::new_alloc();
            tutorial_outline.set_name("TutorialOutline");
            let mut points = Vec::new();
            for i in 0..4 {
                let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::FRAC_PI_2;
                let center = Vector2::new(
                    if i < 2 { 143. } else { -143. },
                    if i == 0 || i == 3 { -204. } else { 204. },
                );
                for j in 0..=12 {
                    let t = angle + j as f32 / 12. * std::f32::consts::FRAC_PI_2;
                    points.push(center + Vector2::new(t.cos(), t.sin()) * 12.);
                }
            }
            let points = PackedVector2Array::from(points.as_slice());
            for (width, color) in [
                (13., Color::from_rgb(0.025, 0.04, 0.045)),
                (6., Color::from_rgb(0.23, 0.62, 0.52)),
                (2.5, Color::from_rgb(0.83, 1., 0.92)),
            ] {
                let mut line = Line2D::new_alloc();
                line.set_points(&points);
                line.set_width(width);
                line.set_closed(true);
                line.set_antialiased(true);
                line.set_default_color(color);
                tutorial_outline.add_child(&line);
            }
            for i in 0..4 {
                let x = if i % 2 == 0 { -1. } else { 1. };
                let y = if i < 2 { -1. } else { 1. };
                let mut glyph = Line2D::new_alloc();
                let points: Vec<Vector2> = (0..=24)
                    .map(|j| {
                        let angle = j as f32 / 24. * std::f32::consts::FRAC_PI_2;
                        Vector2::new(
                            x * (142. + 20. * angle.cos()),
                            y * (203. + 20. * angle.sin()),
                        )
                    })
                    .collect();
                glyph.set_points(&PackedVector2Array::from(points.as_slice()));
                glyph.set_begin_cap_mode(godot::classes::line_2d::LineCapMode::ROUND);
                glyph.set_end_cap_mode(godot::classes::line_2d::LineCapMode::ROUND);
                glyph.set_width(4.);
                glyph.set_antialiased(true);
                glyph.set_default_color(Color::from_rgb(0.97, 0.78, 0.43));
                tutorial_outline.add_child(&glyph);
            }
            tutorial_outline.hide();
            card.add_child(&tutorial_outline);
            self.anchor.add_child(&card);
            self.cards.push(CardView {
                id: *id,
                node: card,
                face,
                deal: Some(CardDeal {
                    start: deal_start,
                    elapsed: 0.0,
                    delay: new_card_index as f32 * CARD_DEAL_STAGGER,
                }),
            });
            new_card_index += 1;
            created.push((*id, kind));
        }
        created
    }
    pub fn layout(&mut self, battle: &DemoCombat, s: &DemoSnapshot, ctx: HandLayout<'_>, dt: f32) {
        let hand_ids = &s.zones.hand;
        let hover = ctx.hover;
        let cursor = ctx.cursor;
        let n = hand_ids.len();
        let spacing = if n > 1 {
            (980.0 / (n - 1) as f32).min(160.0)
        } else {
            0.0
        };
        for c in &mut self.cards {
            let i = hand_ids.iter().position(|id| *id == c.id).unwrap();
            let f = if n > 1 {
                i as f32 / (n - 1) as f32 * 2.0 - 1.0
            } else {
                0.0
            };
            let mut pos = Vector2::new(
                (i as f32 - (n as f32 - 1.0) / 2.0) * spacing,
                12.0 * f * f - 8.0,
            );
            let selected = hover == Some(c.id);
            let mut scale = if selected { 0.78 } else { 0.54 };
            let mut angle = f * 0.10;
            let mut z = i as i32;
            if selected {
                pos.y -= 72.0;
                angle = 0.0;
                z = 40;
            }
            if let Some(h) = ctx.held
                && h.id == c.id
                && h.moved
            {
                if battle.card_kind(c.id).unwrap().target() == Target::Boss {
                    pos.y -= 72.0;
                    scale = 0.64;
                } else {
                    pos = cursor + h.grab;
                    scale = 0.64;
                }
                angle = 0.0;
                z = 50;
            }
            if let Some(hi) = hover.and_then(|id| hand_ids.iter().position(|x| *x == id))
                && i != hi
            {
                pos.x += (i as f32 - hi as f32).signum() * (50.0 / (i.abs_diff(hi) as f32));
            }
            if let Some(mut deal) = c.deal {
                deal.elapsed += dt;
                if deal.elapsed < deal.delay {
                    c.node.hide();
                    c.node.set_position(deal.start);
                    c.node.set_scale(Vector2::splat(CARD_DEAL_START_SCALE));
                    c.node.set_rotation(0.0);
                    c.deal = Some(deal);
                } else {
                    c.node.show();
                    let t = ((deal.elapsed - deal.delay) / CARD_DEAL_DURATION).clamp(0.0, 1.0);
                    if t < 1.0 {
                        let eased = 1.0 - (1.0 - t).powi(3);
                        c.node.set_position(
                            deal.start.lerp(pos, eased)
                                + Vector2::new(0.0, -48.0 * (std::f32::consts::PI * t).sin()),
                        );
                        c.node.set_scale(Vector2::splat(
                            CARD_DEAL_START_SCALE + (scale - CARD_DEAL_START_SCALE) * eased,
                        ));
                        c.node.set_rotation(angle * eased);
                        c.node.set_z_index(20 + i as i32);
                        c.deal = Some(deal);
                    } else {
                        c.node.set_position(pos);
                        c.node.set_scale(Vector2::splat(scale));
                        c.node.set_rotation(angle);
                        c.node.set_z_index(z);
                        c.deal = None;
                    }
                }
            } else {
                let a = 1.0 - (-22.0 * dt).exp();
                let current_pos = c.node.get_position();
                let current_scale = c.node.get_scale();
                let rotation = c.node.get_rotation();
                c.node.set_position(current_pos.lerp(pos, a));
                c.node
                    .set_scale(current_scale.lerp(Vector2::splat(scale), a));
                c.node.set_rotation(rotation + (angle - rotation) * a);
                c.node.set_z_index(z);
            }
            let rejected = ctx.rejected.is_some_and(|(id, _)| id == c.id);
            let guided = s.tutorial.is_some_and(|t| {
                !t.is_complete() && !t.playing && t.expected_card() == battle.card_kind(c.id)
            });
            let mut highlight = c.node.get_node_as::<Control>("CardContainer/Highlight");
            highlight.set_visible(selected || rejected);
            let mut tutorial_outline = c.node.get_node_as::<Node2D>("TutorialOutline");
            tutorial_outline.set_visible(guided && !ctx.overlay_open && !ctx.pile_open);
            tutorial_outline.set_modulate(Color::from_rgba(
                1.,
                1.,
                1.,
                0.83 + 0.17 * (ctx.elapsed * 3.).sin(),
            ));
            highlight.set_modulate(if rejected {
                Color::from_rgba(1., 0.35, 0.45, 0.9)
            } else {
                Color::from_rgba(0.65, 1., 0.85, 0.65 + 0.25 * (ctx.elapsed * 4.).sin())
            });
            c.node
                .get_node_as::<Line2D>("RejectedMark")
                .set_visible(rejected);
            let kind = battle.card_kind(c.id).unwrap();
            let allowed = s.tutorial.is_none_or(|t| t.allows_card(kind));
            let can_pay = kind.cost() <= s.available_energy;
            let playable = battle.can_play_card(c.id) && !ctx.overlay_open && !ctx.pile_open;
            let mut playable_glow = c
                .node
                .get_node_as::<godot::classes::TextureRect>("CardContainer/PlayableGlow");
            playable_glow.set_visible(playable);
            if playable {
                let pulse = 0.76 + 0.12 * (ctx.elapsed * 2.6 + i as f32 * 0.17).sin();
                playable_glow.set_modulate(Color::from_rgba(1., 1., 1., pulse));
            }
            c.face.refresh(battle);
            c.node
                .get_node_as::<godot::classes::TextureRect>(
                    "CardContainer/EnergyIcon/UnplayableEnergyIcon",
                )
                .set_visible(!can_pay);
            c.node.set_modulate(if s.reserved_cards.contains(&c.id) {
                Color::from_rgba(0.65, 0.8, 1.0, 0.55)
            } else if !allowed
                || s.phase == CombatPhase::Enemy
                || s.pending_choice.is_some()
                || s.ultimate_active
                || ctx.overlay_open
            {
                Color::from_rgba(0.6, 0.65, 0.7, 0.55)
            } else if !can_pay {
                Color::from_rgb(0.85, 0.55, 0.5)
            } else {
                Color::WHITE
            });
        }
    }
    pub fn advance_flights(&mut self, dt: f32) {
        self.flights.retain_mut(|f| {
            f.age += dt;
            let t = (f.age / 0.32).min(1.0);
            f.node.set_position(
                f.start.lerp(Vector2::new(500.0, 15.0), t)
                    + Vector2::new(0.0, -70.0 * (std::f32::consts::PI * t).sin()),
            );
            f.node.set_scale(Vector2::splat(0.52 * (1.0 - t * 0.7)));
            f.node
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - t));
            if t >= 1.0 {
                f.node.queue_free();
                false
            } else {
                true
            }
        });
    }
    pub fn reset(&mut self) {
        for f in &mut self.flights {
            f.node.queue_free();
        }
        self.flights.clear();
        for c in &mut self.cards {
            c.node.queue_free();
        }
        self.cards.clear();
    }
}
