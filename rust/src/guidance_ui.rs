//! Presentation-only action hints and the temporary Esc settings overlay.
use crate::combat::{BattleResult, DemoSnapshot};
use crate::presentation::{button, rect, text};
use godot::classes::control::MouseFilter;
use godot::classes::{
    Button, Control, Line2D, MarginContainer, Node2D, PanelContainer, Polygon2D, StyleBoxFlat,
    VBoxContainer,
};
use godot::prelude::*;

pub struct Gesture {
    pub origin: Option<Vector2>,
    pub target: Vector2,
    pub holding: bool,
}

pub struct GuidanceUi {
    pointer: Gd<Node2D>,
    route: Gd<Node2D>,
    dashes: Vec<(Gd<Line2D>, Gd<Line2D>)>,
    arrowhead: (Gd<Line2D>, Gd<Line2D>),
    destination: Gd<Node2D>,
    age: f32,
    step: Option<u8>,
}
impl GuidanceUi {
    pub fn new(stage: &mut Gd<Control>) -> Self {
        let mut route = Node2D::new_alloc();
        route.set_name("TutorialDragPath");
        route.set_z_index(154);
        stage.add_child(&route);
        let mut dashes = Vec::new();
        for _ in 0..12 {
            dashes.push(contrast_line(&mut route));
        }
        let arrowhead = contrast_line(&mut route);
        let mut destination = Node2D::new_alloc();
        destination.set_name("TutorialTargetCorners");
        destination.set_z_index(155);
        stage.add_child(&destination);
        for i in 0..4 {
            let (mut back, mut front) = contrast_line(&mut destination);
            let points = PackedVector2Array::from(&[
                Vector2::new(-33., -17.),
                Vector2::new(-33., -33.),
                Vector2::new(-17., -33.),
            ]);
            for line in [&mut back, &mut front] {
                line.set_points(&points);
                line.set_rotation(i as f32 * std::f32::consts::FRAC_PI_2);
            }
        }
        // A familiar, filled pointer with a dark silhouette; no floating mouse diagram.
        let mut pointer = Node2D::new_alloc();
        pointer.set_name("TutorialGesture");
        pointer.set_z_index(165);
        stage.add_child(&pointer);
        let shape = PackedVector2Array::from(&[
            Vector2::ZERO,
            Vector2::new(0., 37.),
            Vector2::new(10., 28.),
            Vector2::new(18., 45.),
            Vector2::new(26., 41.),
            Vector2::new(18., 25.),
            Vector2::new(32., 25.),
        ]);
        let mut fill = Polygon2D::new_alloc();
        fill.set_color(Color::from_rgb(1., 0.97, 0.87));
        fill.set_polygon(&shape);
        fill.set_antialiased(true);
        pointer.add_child(&fill);
        let mut outline = Line2D::new_alloc();
        outline.set_points(&shape);
        outline.set_closed(true);
        outline.set_width(3.5);
        outline.set_antialiased(true);
        outline.set_default_color(Color::from_rgb(0.025, 0.02, 0.035));
        pointer.add_child(&outline);
        let mut ui = Self {
            pointer,
            route,
            dashes,
            arrowhead,
            destination,
            age: 0.,
            step: None,
        };
        ui.reset();
        ui
    }
    pub fn reset(&mut self) {
        self.age = 0.;
        self.step = None;
        self.hide_gesture();
    }
    fn hide_gesture(&mut self) {
        self.pointer.hide();
        self.route.hide();
        self.destination.hide();
    }
    pub fn update(&mut self, s: &DemoSnapshot, gesture: Gesture, blocked: bool, dt: f32) {
        let Gesture {
            origin,
            target,
            holding,
        } = gesture;
        self.hide_gesture();
        let Some(t) = s.tutorial else {
            return;
        };
        if self.step != Some(t.step) {
            self.age = 0.;
            self.step = Some(t.step);
        }
        self.age += dt;
        if blocked || t.is_complete() || t.playing || s.battle_result != BattleResult::InProgress {
            return;
        }
        self.destination.set_position(target);
        self.destination.show();
        if holding {
            return;
        }
        self.pointer.show();
        let cycle = self.age % 3.2;
        let progress = ((cycle - 0.6) / 1.8).clamp(0., 1.);
        let eased = progress * progress * (3. - 2. * progress);
        let start = origin.unwrap_or(target + Vector2::new(0., -8.));
        let control = (start + target) * 0.5 + Vector2::new(0., -70.);
        let at = |u: f32| start * (1. - u).powi(2) + control * (2. * u * (1. - u)) + target * u * u;
        self.pointer
            .set_position(if origin.is_some() { at(eased) } else { target });
        // Compress slightly while held, release at the destination, then repeat.
        self.pointer
            .set_scale(Vector2::splat(if cycle < 2.4 { 0.9 } else { 1. }));
        self.pointer.set_modulate(Color::from_rgba(
            1.,
            1.,
            1.,
            if cycle > 2.8 { (3.2 - cycle) / 0.4 } else { 1. },
        ));
        if origin.is_some() {
            self.route.show();
            for (i, (back, front)) in self.dashes.iter_mut().enumerate() {
                let u = 0.06 + i as f32 * 0.069;
                let points = PackedVector2Array::from(&[at(u), at(u + 0.038)]);
                back.set_points(&points);
                front.set_points(&points);
            }
            let tip = at(0.96);
            let direction = (target - control).normalized();
            let side = direction.orthogonal();
            let points = PackedVector2Array::from(&[
                tip - direction * 14. + side * 8.,
                tip,
                tip - direction * 14. - side * 8.,
            ]);
            self.arrowhead.0.set_points(&points);
            self.arrowhead.1.set_points(&points);
        }
    }
}

fn contrast_line(parent: &mut Gd<Node2D>) -> (Gd<Line2D>, Gd<Line2D>) {
    let mut back = Line2D::new_alloc();
    back.set_width(7.);
    back.set_antialiased(true);
    back.set_default_color(Color::from_rgb(0.025, 0.02, 0.035));
    parent.add_child(&back);
    let mut front = Line2D::new_alloc();
    front.set_width(2.5);
    front.set_antialiased(true);
    front.set_default_color(Color::from_rgb(1., 0.92, 0.72));
    parent.add_child(&front);
    (back, front)
}

pub struct SettingsUi {
    overlay: Gd<Control>,
    pub audio: Gd<Button>,
}
impl SettingsUi {
    pub fn new(stage: &mut Gd<Control>, root: &Gd<Node2D>) -> Self {
        let mut overlay = Control::new_alloc();
        overlay.set_name("SettingsOverlay");
        overlay.set_theme(&load::<godot::classes::Theme>(
            "res://themes/combat/combat_theme.tres",
        ));
        overlay.set_size(Vector2::new(1600., 900.));
        overlay.set_mouse_filter(MouseFilter::STOP);
        overlay.set_z_index(500);
        stage.add_child(&overlay);
        let mut shade = rect(
            &mut overlay.clone().upcast(),
            Vector2::ZERO,
            Vector2::new(1600., 900.),
            Color::from_rgba(0.01, 0.025, 0.035, 0.78),
        );
        shade.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        let mut panel = PanelContainer::new_alloc();
        panel.set_name("SettingsPanel");
        panel.set_custom_minimum_size(Vector2::new(360., 0.));
        let mut style = StyleBoxFlat::new_gd();
        style.set_bg_color(Color::from_rgb(0.035, 0.085, 0.105));
        style.set_border_color(Color::from_rgb(0.45, 0.76, 0.7));
        style.set_border_width_all(1);
        panel.add_theme_stylebox_override("panel", &style);
        overlay.add_child(&panel);
        let mut padding = MarginContainer::new_alloc();
        for side in ["left", "right", "top", "bottom"] {
            padding.add_theme_constant_override(&format!("margin_{side}"), 24);
        }
        panel.add_child(&padding);
        let mut content = VBoxContainer::new_alloc();
        content.add_theme_constant_override("separation", 18);
        padding.add_child(&content);
        let mut parent = content.upcast();
        text(
            &mut parent,
            "Title",
            "设置",
            Vector2::ZERO,
            Vector2::ZERO,
            26,
        );
        let mut audio = button(
            &mut parent,
            "SoundToggle",
            "音量：60%",
            Vector2::ZERO,
            Vector2::ZERO,
            &root.callable("on_audio_toggle"),
        );
        let mut close = button(
            &mut parent,
            "Resume",
            "返回战斗",
            Vector2::ZERO,
            Vector2::ZERO,
            &root.callable("on_settings"),
        );
        for b in [&mut audio, &mut close] {
            b.set_z_index(0);
            b.set_custom_minimum_size(Vector2::new(300., 48.));
        }
        overlay.hide();
        Self { overlay, audio }
    }
    pub fn is_open(&self) -> bool {
        self.overlay.is_visible()
    }
    pub fn toggle(&mut self) {
        let show = !self.is_open();
        self.overlay.set_visible(show);
        if show && let Some(mut parent) = self.overlay.get_parent() {
            parent.move_child(&self.overlay, -1);
        }
    }
    pub fn close(&mut self) {
        self.overlay.hide();
    }
    pub fn layout(&mut self, top: Vector2, size: Vector2) {
        self.overlay.set_position(top);
        self.overlay.set_size(size);
        let mut panel = self.overlay.get_node_as::<Control>("SettingsPanel");
        let panel_size = panel.get_size();
        panel.set_position((size - panel_size) * 0.5);
    }
}
