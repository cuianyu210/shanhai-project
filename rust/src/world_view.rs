//! Godot projection of a persistent Rust village. Map changes only rebuild visual nodes.
mod life_ui;
use crate::{
    guidance_ui::SettingsUi,
    ui_common::{rect, text},
    world::{
        GameSession, World,
        save::{Arrival, INTRO_SECONDS},
    },
};
use godot::{
    classes::{
        ColorRect, Control, Label, Node2D, PackedScene, Sprite2D, Texture2D, Theme,
        canvas_item::TextureFilter,
    },
    prelude::*,
};
use life_ui::LifeUi;
use std::collections::BTreeMap;

pub struct WorldView {
    root: Gd<Node2D>,
    map: Option<Gd<Node2D>>,
    current: String,
    scenery: Vec<Gd<Sprite2D>>,
    sprites: BTreeMap<String, Gd<Sprite2D>>,
    elapsed: f32,
    gesture: Option<Gd<Sprite2D>>,
    workers: BTreeMap<String, Gd<Sprite2D>>,
    rods: BTreeMap<String, life_ui::Tackle>,
    pub settings: SettingsUi,
    life: LifeUi,
    title: Gd<Label>,
    hint: Gd<Label>,
    dialog: Gd<ColorRect>,
    speaker: Gd<Label>,
    sentence: Gd<Label>,
    fade: Gd<ColorRect>,
    background: Gd<ColorRect>,
}
fn parchment(parent: &mut Gd<Node>, name: &str, pos: Vector2, size: Vector2) -> Gd<ColorRect> {
    let mut card = rect(parent, pos, size, Color::from_rgba(0.045, 0.13, 0.14, 0.93));
    card.set_name(name);
    rect(
        &mut card.clone().upcast(),
        Vector2::ZERO,
        Vector2::new(5., size.y),
        Color::from_rgb(0.91, 0.51, 0.28),
    );
    card
}
fn gesture(parent: &mut Gd<Node2D>, name: &str, asset: &str, cols: i32, rows: i32) -> Gd<Sprite2D> {
    let mut sprite = Sprite2D::new_alloc();
    sprite.set_name(name);
    sprite.set_texture(&load::<Texture2D>(&format!(
        "res://images/world/actor_{asset}.png"
    )));
    sprite.set_texture_filter(TextureFilter::LINEAR);
    sprite.set_hframes(cols);
    sprite.set_vframes(rows);
    // Baked gesture cells: 56 x 64 world units, feet anchored at (22, 56).
    sprite.set_offset(Vector2::new(24., -96.));
    sprite.set_scale(Vector2::splat(0.25));
    parent.add_child(&sprite);
    sprite
}
impl WorldView {
    pub fn new(mut stage: Gd<Node>, mut settings: SettingsUi) -> Self {
        let mut background = rect(
            &mut stage,
            Vector2::ZERO,
            Vector2::ZERO,
            Color::from_rgb(0.08, 0.15, 0.16),
        );
        background.set_z_index(-10);
        let mut root = Node2D::new_alloc();
        root.set_name("Tanggu");
        stage.add_child(&root);
        let mut hud = Control::new_alloc();
        hud.set_name("WorldHUD");
        hud.set_theme(&load::<Theme>("res://themes/combat/combat_theme.tres"));
        stage.add_child(&hud);
        let mut ui = hud.upcast::<Node>();
        let mut heading = parchment(
            &mut ui,
            "Location",
            Vector2::new(28., 27.),
            Vector2::new(212., 54.),
        );
        let title = text(
            &mut heading.clone().upcast(),
            "Area",
            "",
            Vector2::new(0., 8.),
            Vector2::new(212., 36.),
            25,
        );
        heading.set_z_index(5);
        let mut hint = text(
            &mut ui,
            "Controls",
            "",
            Vector2::ZERO,
            Vector2::new(440., 40.),
            21,
        );
        hint.add_theme_color_override("font_outline_color", Color::from_rgb(0.05, 0.13, 0.14));
        hint.add_theme_constant_override("outline_size", 7);
        let dialog = parchment(&mut ui, "Dialogue", Vector2::ZERO, Vector2::new(860., 147.));
        let mut inner = dialog.clone().upcast();
        let mut speaker = text(
            &mut inner,
            "Speaker",
            "",
            Vector2::new(36., 16.),
            Vector2::new(640., 36.),
            24,
        );
        speaker.set_horizontal_alignment(godot::global::HorizontalAlignment::LEFT);
        speaker.add_theme_color_override("font_color", Color::from_rgb(0.56, 0.89, 0.76));
        let mut sentence = text(
            &mut inner,
            "Line",
            "",
            Vector2::new(36., 63.),
            Vector2::new(793., 44.),
            25,
        );
        sentence.set_horizontal_alignment(godot::global::HorizontalAlignment::LEFT);
        text(
            &mut inner,
            "Dismiss",
            "Esc  收起",
            Vector2::new(725., 103.),
            Vector2::new(110., 32.),
            18,
        );
        let life = LifeUi::new(&mut ui);
        settings.move_to_world(&ui);
        let mut fade = rect(&mut ui, Vector2::ZERO, Vector2::ZERO, Color::BLACK);
        fade.set_z_index(600);
        Self {
            root,
            map: None,
            current: String::new(),
            scenery: Vec::new(),
            sprites: BTreeMap::new(),
            elapsed: 0.,
            gesture: None,
            workers: BTreeMap::new(),
            rods: BTreeMap::new(),
            settings,
            life,
            title,
            hint,
            dialog,
            speaker,
            sentence,
            fade,
            background,
        }
    }
    fn load_map(&mut self, w: &World) {
        self.sprites.clear();
        self.workers.clear();
        self.rods.clear();
        self.gesture = None;
        self.scenery.clear();
        if let Some(mut old) = self.map.take() {
            old.hide();
            old.queue_free();
        }
        let mut node = load::<PackedScene>(w.map().scene.as_str()).instantiate_as::<Node2D>();
        node.set_name(w.map_id());
        self.root.add_child(&node);
        self.life.load_map(&mut node, w.map_id());
        for (i, (kind, _)) in w.props().enumerate() {
            if let Some(prop) = node.try_get_node_as::<Sprite2D>(&format!("{kind}_{i}")) {
                self.scenery.push(prop);
            }
        }
        for (id, _, look) in w.actors() {
            let mut sprite = Sprite2D::new_alloc();
            sprite.set_name(id);
            sprite.set_texture(&load::<Texture2D>(&format!(
                "res://images/world/actor{look}.png"
            )));
            sprite.set_texture_filter(TextureFilter::LINEAR);
            sprite.set_hframes(4);
            sprite.set_vframes(4);
            sprite.set_offset(Vector2::new(0., -92.));
            node.add_child(&sprite);
            self.sprites.insert(id.to_owned(), sprite);
            if let Some(job) = w.assigned_work(id) {
                self.workers.insert(
                    id.to_owned(),
                    gesture(&mut node, &format!("Work_{id}"), job.asset(), 6, 6),
                );
                if job == crate::world::Activity::Fish {
                    self.rods.insert(
                        id.to_owned(),
                        life_ui::Tackle::new(&mut node, &format!("Rod_{id}")),
                    );
                }
            }
        }
        if let Some(action) = w.arrival() {
            let asset = match action {
                Arrival::Fishing => None,
                Arrival::Tea => Some("tea"),
                Arrival::Herbs => Some("herbs"),
                Arrival::Silk => Some("silk"),
                Arrival::Fruit => Some("fruit"),
            };
            if let Some(key) = asset {
                let mut sprite = gesture(&mut node, "Arrival", key, 12, 9);
                let [x, y] = w.player();
                sprite.set_position(Vector2::new(x, y));
                self.gesture = Some(sprite);
            }
        }
        self.title.set_text(w.map().name.as_str());
        self.current = w.map_id().to_owned();
        self.map = Some(node);
    }
    pub fn render(&mut self, session: &GameSession, size: Vector2, dt: f32) {
        let w = &session.world;
        if self.current != w.map_id() {
            self.load_map(w);
        }
        if !self.settings.is_open() {
            self.elapsed += dt;
        }
        self.background.set_size(size);
        self.settings.layout(Vector2::ZERO, size);
        let [width, height] = w.map().size;
        let [x, y] = w.player();
        let scale = if w.map().scroll {
            2.34_f32.max(size.x / width).max(size.y / height)
        } else {
            (size.x / width).min(size.y / height)
        };
        let offset = |view: f32, extent: f32, pos: f32, anchor: f32| {
            if view >= extent * scale {
                (view - extent * scale) / 2.
            } else {
                (view * anchor - pos * scale).clamp(view - extent * scale, 0.)
            }
        };
        self.root.set_position(Vector2::new(
            offset(size.x, width, x, 0.5),
            offset(size.y, height, y, 0.64),
        ));
        self.root.set_scale(Vector2::splat(scale));
        // Start close to the activity and ease back to the normal walk camera.
        // Movement cancels the tableau immediately, including its temporary camera framing.
        if w.arrival().is_some() {
            let t = (w.arrival_time() / INTRO_SECONDS).clamp(0., 1.);
            let weight = 1. - t * t * (3. - 2. * t);
            let zoom = 1. + 0.52 * weight;
            let start = self.root.get_position();
            let mut anchor = Vector2::new(x + 10., y - 22.);
            if w.arrival() == Some(Arrival::Fishing) {
                anchor.x += 24.;
            }
            let mut pos = (start + anchor * scale).lerp(size * 0.5, weight) - anchor * scale * zoom;
            for (offset, view, extent) in
                [(&mut pos.x, size.x, width), (&mut pos.y, size.y, height)]
            {
                let gap = view - extent * scale * zoom;
                *offset = if gap > 0. {
                    gap * 0.5
                } else {
                    offset.clamp(gap, 0.)
                };
            }
            self.root.set_position(pos);
            self.root.set_scale(Vector2::splat(scale * zoom));
        }
        if let Some(gesture) = &mut self.gesture {
            if w.arrival().is_some() {
                gesture.set_frame(((w.arrival_time() * 30.) as i32).min(107));
            } else {
                gesture.hide();
                gesture.queue_free();
                self.gesture = None;
            }
        }
        // Keep the player legible under trees and tall roofs without changing Y order.
        for item in &mut self.scenery {
            let origin = item.get_position();
            let covered = y < origin.y
                && item
                    .get_rect()
                    .contains_point((Vector2::new(x, y - 20.) - origin) / item.get_scale());
            item.set_self_modulate(Color::from_rgba(
                1.,
                1.,
                1.,
                if covered { 0.53 } else { 1. },
            ));
        }
        for (id, p, _) in w.actors() {
            let sprite = self.sprites.get_mut(id).unwrap();
            let [u, v] = p.feet;
            let work = w.activity(id);
            if let Some(worker) = self.workers.get_mut(id) {
                worker.set_visible(work.is_some());
                if let Some((_, phase)) = work {
                    worker.set_position(Vector2::new(u, v));
                    worker.set_frame((phase * 36. * w.work_cycles(id)) as i32 % 36);
                }
            }
            if let Some(rod) = self.rods.get_mut(id) {
                rod.pose(p.feet, work.map(|(_, phase)| phase * 5.), -17.);
            }
            sprite.set_visible(work.is_none() && (id != "hero" || self.gesture.is_none()));
            sprite.set_position(Vector2::new(u, v));
            let frame = if p.walking {
                (self.elapsed * 9.) as i32 % 4
            } else {
                0
            };
            let facing = if id == "hero" && w.life().panel == crate::world::life::Panel::Fishing {
                2
            } else {
                p.facing
            };
            sprite.set_frame(i32::from(facing) * 4 + frame);
            let breath = if !p.walking {
                1.0 + (self.elapsed * 2.4 + u).sin() * 0.012
            } else {
                1.
            };
            sprite.set_scale(Vector2::new(0.25, 0.25 * breath));
        }
        self.dialog
            .set_position(Vector2::new((size.x - 860.) / 2., size.y - 188.));
        self.dialog.set_visible(w.speech().is_some());
        if let Some(t) = w.speech() {
            self.speaker.set_text(t.name.as_str());
            self.sentence.set_text(t.line.as_str());
        }
        self.life.render(w, size, self.settings.is_open());
        self.hint
            .set_visible(w.speech().is_none() && !self.settings.is_open() && !w.life().modal());
        self.hint
            .set_position(Vector2::new((size.x - 440.) / 2., size.y - 62.));
        let prompt = w.prompt();
        let hint = if let Some(action) = w.arrival() {
            action.caption()
        } else if let Some(text) = prompt.as_deref() {
            text
        } else if w.map_id() == "inn" {
            "W A S D  移动      E  交互      Esc  设置"
        } else {
            ""
        };
        self.hint.set_text(hint);
        self.fade.set_size(size);
        self.fade.set_color(Color::from_rgba(
            0.,
            0.,
            0.,
            session.fade.max(w.lock / 0.32).min(1.),
        ));
    }
}
