//! Presentation-only action hints and the temporary Esc settings overlay.
use crate::combat::{BattleResult, DemoSnapshot};
use crate::feedback_audio::{DEFAULT_VOLUME, VolumeChannel};
use crate::ui_common::{button, rect, text};
use godot::classes::control::{MouseFilter, SizeFlags};
use godot::classes::line_2d::{LineCapMode, LineJointMode};
use godot::classes::{
    Control, HBoxContainer, HSlider, Label, Line2D, MarginContainer, Node2D, PanelContainer,
    Polygon2D, StyleBoxFlat, VBoxContainer,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

pub struct Gesture {
    pub origin: Option<Vector2>,
    pub target: Vector2,
    pub target_extent: Vector2,
    pub holding: bool,
}

pub struct GuidanceUi {
    pointer: Gd<Node2D>,
    route: Gd<Node2D>,
    path: (Gd<Line2D>, Gd<Line2D>),
    sheen: Gd<Line2D>,
    arrowhead: (Gd<Line2D>, Gd<Line2D>),
    destination: Gd<Node2D>,
    sparks: Vec<Gd<Polygon2D>>,
    release: f32,
    waiting: bool,
    age: f32,
    step: Option<u8>,
}
impl GuidanceUi {
    pub fn new(stage: &mut Gd<Control>) -> Self {
        let mut route = Node2D::new_alloc();
        route.set_name("TutorialDragPath");
        route.set_z_index(154);
        stage.add_child(&route);
        let path = contrast_line(&mut route);
        let mut sheen = Line2D::new_alloc();
        sheen.set_width(3.8);
        sheen.set_antialiased(true);
        sheen.set_joint_mode(LineJointMode::ROUND);
        sheen.set_begin_cap_mode(LineCapMode::ROUND);
        sheen.set_end_cap_mode(LineCapMode::ROUND);
        sheen.set_default_color(Color::from_rgb(0.9, 1., 0.96));
        route.add_child(&sheen);
        let arrowhead = contrast_line(&mut route);
        let mut destination = Node2D::new_alloc();
        destination.set_name("TutorialTargetCorners");
        destination.set_z_index(155);
        stage.add_child(&destination);
        for i in 0..4 {
            let (mut back, mut front) = contrast_line(&mut destination);
            let points: Vec<Vector2> = (0..=24)
                .map(|j| {
                    let angle = std::f32::consts::PI + j as f32 / 24. * std::f32::consts::FRAC_PI_2;
                    Vector2::new(-22., -22.) + Vector2::new(angle.cos(), angle.sin()) * 24.
                })
                .collect();
            let points = PackedVector2Array::from(points.as_slice());
            for line in [&mut back, &mut front] {
                line.set_points(&points);
                line.set_rotation(i as f32 * std::f32::consts::FRAC_PI_2);
            }
        }
        // Short sun arcs echo the Fusang light with smooth, open contours.
        for i in 0..4 {
            let (mut back, mut front) = contrast_line(&mut destination);
            let points: Vec<Vector2> = (0..=16)
                .map(|j| {
                    let angle = -std::f32::consts::FRAC_PI_2 + (j as f32 / 16. - 0.5) * 0.22;
                    Vector2::new(angle.cos(), angle.sin()) * 59.
                })
                .collect();
            let points = PackedVector2Array::from(points.as_slice());
            for line in [&mut back, &mut front] {
                line.set_points(&points);
                line.set_rotation(i as f32 * std::f32::consts::FRAC_PI_2);
            }
            front.set_default_color(Color::from_rgb(0.96, 0.8, 0.52));
        }
        let mut sparks = Vec::new();
        for i in 0..5 {
            let mut spark = Polygon2D::new_alloc();
            let points: Vec<Vector2> = (0..24)
                .map(|j| {
                    let angle = j as f32 / 24. * std::f32::consts::TAU;
                    Vector2::new(angle.cos(), angle.sin()) * 2.8
                })
                .collect();
            spark.set_polygon(&PackedVector2Array::from(points.as_slice()));
            spark.set_color(if i % 2 == 0 {
                Color::from_rgb(0.97, 0.8, 0.45)
            } else {
                Color::from_rgb(0.72, 1., 0.91)
            });
            spark.set_antialiased(true);
            route.add_child(&spark);
            sparks.push(spark);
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
        fill.set_color(Color::from_rgb(0.87, 1., 0.94));
        fill.set_polygon(&shape);
        fill.set_antialiased(true);
        pointer.add_child(&fill);
        let mut outline = Line2D::new_alloc();
        outline.set_points(&shape);
        outline.set_closed(true);
        outline.set_width(2.5);
        outline.set_joint_mode(LineJointMode::ROUND);
        outline.set_round_precision(16);
        outline.set_antialiased(true);
        outline.set_default_color(Color::from_rgb(0.025, 0.02, 0.035));
        pointer.add_child(&outline);
        let mut ui = Self {
            pointer,
            route,
            path,
            sheen,
            arrowhead,
            destination,
            sparks,
            release: 0.,
            waiting: false,
            age: 0.,
            step: None,
        };
        ui.reset();
        ui
    }
    pub fn reset(&mut self) {
        self.age = 0.;
        self.release = 0.;
        self.waiting = false;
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
            target_extent,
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
        if blocked || t.is_complete() || s.battle_result != BattleResult::InProgress {
            self.waiting = false;
            self.release = 0.;
            return;
        }
        if t.playing {
            if self.waiting {
                self.release = 0.24;
            }
            self.waiting = false;
            self.release = (self.release - dt).max(0.);
            if self.release > 0. {
                self.destination.show();
                self.destination
                    .set_scale(target_extent / 65. * (1. + (0.24 - self.release) * 1.6));
                self.destination.set_modulate(Color::from_rgba(
                    1.,
                    0.87,
                    0.56,
                    self.release / 0.24,
                ));
            }
            return;
        }
        self.waiting = true;
        let breath = (self.age * 3.).sin() * 0.5 + 0.5;
        self.destination
            .set_scale(target_extent / 65. * (0.94 + breath * 0.06));
        self.destination
            .set_modulate(Color::from_rgba(1., 1., 1., 0.8 + breath * 0.2));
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
            let points: Vec<Vector2> = (0..=96).map(|i| at(0.04 + i as f32 / 96. * 0.9)).collect();
            let points = PackedVector2Array::from(points.as_slice());
            self.path.0.set_points(&points);
            self.path.1.set_points(&points);
            let light_start = 0.04 + eased * 0.72;
            let light: Vec<Vector2> = (0..=24)
                .map(|i| at(light_start + i as f32 / 24. * 0.16))
                .collect();
            self.sheen
                .set_points(&PackedVector2Array::from(light.as_slice()));
            for (i, spark) in self.sparks.iter_mut().enumerate() {
                let u = (self.age * 0.36 + i as f32 / 5.).fract();
                spark.set_position(at(0.04 + u * 0.9));
                spark.set_rotation(self.age + i as f32);
                spark.set_scale(Vector2::splat((std::f32::consts::PI * u).sin()));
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
    back.set_width(6.5);
    back.set_joint_mode(LineJointMode::ROUND);
    back.set_begin_cap_mode(LineCapMode::ROUND);
    back.set_end_cap_mode(LineCapMode::ROUND);
    back.set_round_precision(16);
    back.set_antialiased(true);
    back.set_default_color(Color::from_rgb(0.025, 0.02, 0.035));
    parent.add_child(&back);
    let mut front = Line2D::new_alloc();
    front.set_width(2.5);
    front.set_joint_mode(LineJointMode::ROUND);
    front.set_begin_cap_mode(LineCapMode::ROUND);
    front.set_end_cap_mode(LineCapMode::ROUND);
    front.set_round_precision(16);
    front.set_antialiased(true);
    front.set_default_color(Color::from_rgb(0.75, 1., 0.9));
    parent.add_child(&front);
    (back, front)
}

pub struct SettingsUi {
    overlay: Gd<Control>,
    resume: Gd<godot::classes::Button>,
    save: Gd<godot::classes::Button>,
    leave: Gd<godot::classes::Button>,
    failure: Gd<Label>,
    sliders: [Gd<HSlider>; 2],
    music_percent: Gd<Label>,
    effects_percent: Gd<Label>,
}
impl SettingsUi {
    fn volume_row(
        parent: &mut Gd<godot::classes::Node>,
        key: &str,
        caption: &str,
        callback: &Callable,
    ) -> (Gd<Label>, Gd<HSlider>) {
        let mut row = HBoxContainer::new_alloc();
        row.set_name(&format!("{key}Row"));
        row.add_theme_constant_override("separation", 14);
        parent.add_child(&row);
        let mut row = row.upcast();
        let mut label = text(
            &mut row,
            &format!("{key}Label"),
            caption,
            Vector2::ZERO,
            Vector2::ZERO,
            20,
        );
        label.set_vertical_alignment(VerticalAlignment::CENTER);
        let mut slider = HSlider::new_alloc();
        slider.set_name(&format!("{key}Volume"));
        slider.set_custom_minimum_size(Vector2::new(210., 40.));
        slider.set_h_size_flags(SizeFlags::EXPAND_FILL);
        slider.set_max(100.);
        slider.set_step(1.);
        slider.set_value(f64::from(DEFAULT_VOLUME));
        for (name, colour) in [
            ("slider", "#325256"),
            ("grabber_area", "#76cbb9"),
            ("grabber_area_highlight", "#a6e9d4"),
        ] {
            let mut bar = StyleBoxFlat::new_gd();
            bar.set_bg_color(Color::from_html(colour).unwrap());
            bar.set_corner_radius_all(3);
            bar.set_content_margin_all(3.);
            slider.add_theme_stylebox_override(name, &bar);
        }
        row.add_child(&slider);
        slider.connect("value_changed", callback);
        let mut percent = text(
            &mut row,
            &format!("{key}Percent"),
            &format!("{DEFAULT_VOLUME}%"),
            Vector2::ZERO,
            Vector2::ZERO,
            18,
        );
        percent.set_custom_minimum_size(Vector2::new(58., 0.));
        percent.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        percent.set_vertical_alignment(VerticalAlignment::CENTER);
        (percent, slider)
    }
    pub fn set_percent(&mut self, channel: VolumeChannel, percent: u8) {
        let label = match channel {
            VolumeChannel::Music => &mut self.music_percent,
            VolumeChannel::Effects => &mut self.effects_percent,
        };
        label.set_text(&format!("{percent}%"));
    }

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
        let (music_percent, music) = Self::volume_row(
            &mut parent,
            "Music",
            "音乐",
            &root.callable("on_music_volume"),
        );
        let (effects_percent, effects) = Self::volume_row(
            &mut parent,
            "Effects",
            "音效",
            &root.callable("on_effects_volume"),
        );
        let mut close = button(
            &mut parent,
            "Resume",
            "返回战斗",
            Vector2::ZERO,
            Vector2::ZERO,
            &root.callable("on_settings"),
        );
        close.set_z_index(0);
        close.set_custom_minimum_size(Vector2::new(300., 48.));
        let mut save = button(
            &mut parent,
            "SaveExit",
            "保存并退出游戏",
            Vector2::ZERO,
            Vector2::ZERO,
            &root.callable("on_save_exit"),
        );
        let mut leave = button(
            &mut parent,
            "DiscardExit",
            "放弃本次进度并退出",
            Vector2::ZERO,
            Vector2::ZERO,
            &root.callable("on_discard_exit"),
        );
        for b in [&mut save, &mut leave] {
            b.set_z_index(0);
            b.set_custom_minimum_size(Vector2::new(300., 48.));
            b.hide();
        }
        let mut failure = text(
            &mut parent,
            "SaveError",
            "",
            Vector2::ZERO,
            Vector2::ZERO,
            18,
        );
        failure.add_theme_color_override("font_color", Color::from_rgb(1., 0.66, 0.45));
        failure.hide();
        overlay.hide();
        Self {
            overlay,
            save,
            leave,
            failure,
            sliders: [music, effects],
            resume: close,
            music_percent,
            effects_percent,
        }
    }
    pub(crate) fn volume(&self) -> [u8; 2] {
        self.sliders.each_ref().map(|s| s.get_value().round() as u8)
    }
    pub(crate) fn restore_volume(&mut self, volume: [u8; 2]) {
        for (s, v) in self.sliders.iter_mut().zip(volume) {
            s.set_value_no_signal(f64::from(v));
        }
        self.set_percent(VolumeChannel::Music, volume[0]);
        self.set_percent(VolumeChannel::Effects, volume[1]);
    }
    pub(crate) fn save_failed(&mut self, reason: &str) {
        self.failure
            .set_text(&format!("未能保存，游戏仍在运行。\n{reason}"));
        self.failure.show();
        self.leave.show();
        self.overlay.show();
    }
    pub(crate) fn can_discard(&self) -> bool {
        self.is_open() && self.leave.is_visible()
    }
    pub(crate) fn move_to_world(&mut self, hud: &Gd<godot::classes::Node>) {
        self.overlay.reparent(hud);
        self.resume.set_text("继续探索");
        self.save.show();
    }
    pub fn is_open(&self) -> bool {
        self.overlay.is_visible()
    }
    pub fn toggle(&mut self) {
        let show = !self.is_open();
        self.leave.hide();
        self.failure.hide();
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
