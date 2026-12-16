//! Godot projection of a persistent Rust village. Map changes only rebuild visual nodes.
use crate::{
    guidance_ui::SettingsUi,
    ui_common::{rect, text},
    world::{GameSession, World},
};
use godot::{
    classes::{
        ColorRect, Control, Label, Node2D, PackedScene, Sprite2D, Texture2D, Theme,
        canvas_item::TextureFilter,
    },
    prelude::*,
};
use std::collections::BTreeMap;

pub struct WorldView {
    root: Gd<Node2D>,
    map: Option<Gd<Node2D>>,
    current: String,
    scenery: Vec<Gd<Sprite2D>>,
    sprites: BTreeMap<String, Gd<Sprite2D>>,
    elapsed: f32,
    pub settings: SettingsUi,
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
            settings,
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
        self.scenery.clear();
        if let Some(mut old) = self.map.take() {
            old.hide();
            old.queue_free();
        }
        let mut node = load::<PackedScene>(w.map().scene.as_str()).instantiate_as::<Node2D>();
        node.set_name(w.map_id());
        self.root.add_child(&node);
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
            sprite.set_position(Vector2::new(u, v));
            let frame = if p.walking {
                (self.elapsed * 9.) as i32 % 4
            } else {
                0
            };
            sprite.set_frame(i32::from(p.facing) * 4 + frame);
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
        self.hint
            .set_visible(w.speech().is_none() && !self.settings.is_open());
        self.hint
            .set_position(Vector2::new((size.x - 440.) / 2., size.y - 62.));
        let prompt = w.prompt();
        let hint = if let Some(text) = prompt.as_deref() {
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
