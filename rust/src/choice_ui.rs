use crate::{
    card_view,
    combat::{ChoiceKind, DemoCombat, PendingChoice},
    presentation::{ignore_mouse, rect, text},
};
use godot::{
    classes::control::{MouseFilter, SizeFlags},
    classes::scroll_container::ScrollMode,
    classes::{
        Button, Control, GridContainer, Label, PackedScene, Panel, ScrollContainer, StyleBoxEmpty,
        StyleBoxFlat, TextureRect,
    },
    prelude::*,
};

pub struct ChoiceUi {
    pub root: Gd<Control>,
    panel: Gd<Panel>,
    scroll: Gd<ScrollContainer>,
    grid: Gd<GridContainer>,
    title: Gd<Label>,
    options: Vec<Gd<Button>>,
    confirm: Gd<Button>,
    request: Option<PendingChoice>,
    selected: Option<u64>,
    owner: Gd<Node2D>,
    card_scene: Gd<PackedScene>,
}

impl ChoiceUi {
    pub fn new(parent: &mut Gd<Control>, owner: &Gd<Node2D>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("CardChoice");
        root.set_size(Vector2::new(1600., 900.));
        root.set_mouse_filter(MouseFilter::STOP);
        root.set_z_index(220);
        parent.add_child(&root);
        let mut shade = rect(
            &mut root.clone().upcast(),
            Vector2::ZERO,
            Vector2::new(1600., 900.),
            Color::from_rgba(0.015, 0.025, 0.035, 0.96),
        );
        shade.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        let mut panel = Panel::new_alloc();
        panel.set_name("Panel");
        panel.set_mouse_filter(MouseFilter::STOP);
        let mut style = StyleBoxFlat::new_gd();
        style.set_bg_color(Color::from_rgb(0.025, 0.055, 0.075));
        style.set_border_color(Color::from_rgb(0.3, 0.5, 0.49));
        style.set_border_width_all(1);
        panel.add_theme_stylebox_override("panel", &style);
        root.add_child(&panel);
        let mut title = text(
            &mut panel.clone().upcast(),
            "Title",
            "",
            Vector2::new(28., 22.),
            Vector2::new(1300., 42.),
            28,
        );
        title.set_horizontal_alignment(godot::global::HorizontalAlignment::LEFT);
        title.add_theme_color_override("font_shadow_color", Color::TRANSPARENT_BLACK);
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_name("Scroll");
        scroll.set_clip_contents(true);
        scroll.set_horizontal_scroll_mode(ScrollMode::DISABLED);
        scroll.set_vertical_scroll_mode(ScrollMode::AUTO);
        panel.add_child(&scroll);
        let mut grid = GridContainer::new_alloc();
        grid.set_name("Grid");
        grid.set_columns(5);
        grid.set_h_size_flags(SizeFlags::SHRINK_CENTER);
        grid.set_mouse_filter(MouseFilter::PASS);
        grid.add_theme_constant_override("h_separation", 18);
        grid.add_theme_constant_override("v_separation", 18);
        scroll.add_child(&grid);
        let mut bar = scroll
            .get_v_scroll_bar()
            .expect("ScrollContainer vertical bar");
        let mut track = StyleBoxFlat::new_gd();
        track.set_bg_color(Color::from_rgb(0.09, 0.16, 0.19));
        track.set_content_margin_all(7.);
        bar.add_theme_stylebox_override("scroll", &track);
        for (name, color) in [
            ("grabber", Color::from_rgb(0.45, 0.72, 0.68)),
            ("grabber_highlight", Color::from_rgb(0.66, 0.95, 0.85)),
            ("grabber_pressed", Color::from_rgb(0.8, 1., 0.9)),
        ] {
            let mut thumb = StyleBoxFlat::new_gd();
            thumb.set_bg_color(color);
            thumb.set_content_margin_all(8.);
            thumb.set_corner_radius_all(3);
            bar.add_theme_stylebox_override(name, &thumb);
        }
        let mut confirm = Button::new_alloc();
        confirm.set_name("Confirm");
        confirm.set_text("确认");
        confirm.set_size(Vector2::new(210., 54.));
        confirm.add_theme_font_size_override("font_size", 24);
        confirm.connect("pressed", &owner.callable("on_choice_confirm"));
        panel.add_child(&confirm);
        root.hide();
        Self {
            root,
            panel,
            scroll,
            grid,
            title,
            options: vec![],
            confirm,
            request: None,
            selected: None,
            owner: owner.clone(),
            card_scene: load("res://scenes/cards/card.tscn"),
        }
    }
    pub fn layout(&mut self, top: Vector2, size: Vector2) {
        self.root.set_position(top);
        self.root.set_size(size);
        let width = (size.x - 64.).clamp(320., 1480.);
        let height = (size.y - 64.).max(400.);
        self.panel
            .set_position((size - Vector2::new(width, height)) * 0.5);
        self.panel.set_size(Vector2::new(width, height));
        self.title.set_size(Vector2::new(width - 56., 42.));
        self.scroll.set_position(Vector2::new(24., 84.));
        self.scroll
            .set_size(Vector2::new(width - 48., height - 174.));
        self.confirm
            .set_position(Vector2::new((width - 210.) * 0.5, height - 72.));
        let columns = ((width - 48. - 24. + 18.) / 282.).floor().max(1.) as i32;
        if self.grid.get_columns() != columns {
            self.grid.set_columns(columns);
        }
    }
    pub fn pick(&mut self, index: usize) {
        if let Some(id) = self.request.as_ref().and_then(|r| r.candidates.get(index)) {
            self.selected = Some(*id);
        }
    }
    pub fn selection(&self) -> Option<(u64, u64)> {
        Some((self.request.as_ref()?.id, self.selected?))
    }
    pub fn update(&mut self, b: &DemoCombat) {
        let snapshot = b.snapshot();
        let choice = snapshot.pending_choice;
        let changed = self.request.as_ref() != choice.as_ref();
        self.root.set_visible(choice.is_some());
        if changed {
            self.selected = None;
            self.scroll.set_v_scroll(0);
            for mut option in self.options.drain(..) {
                self.grid.remove_child(&option);
                option.queue_free();
            }
            if let Some(request) = &choice {
                for (index, _) in request.candidates.iter().enumerate() {
                    let mut option = Button::new_alloc();
                    option.set_name(&format!("Option{index}"));
                    option.set_custom_minimum_size(Vector2::new(264., 356.));
                    option.set_mouse_filter(MouseFilter::PASS);
                    option.set_force_pass_scroll_events(true);
                    let empty = StyleBoxEmpty::new_gd();
                    for state in ["normal", "hover", "pressed", "focus", "disabled"] {
                        option.add_theme_stylebox_override(state, &empty);
                    }
                    option.connect(
                        "pressed",
                        &self
                            .owner
                            .callable("on_choice_pick")
                            .bind(&[(index as i64).to_variant()]),
                    );
                    self.grid.add_child(&option);
                    let mut card = self.card_scene.instantiate_as::<Control>();
                    card.set_name("Preview");
                    option.add_child(&card);
                    card.set_position(Vector2::new(132., 172.));
                    card.set_scale(Vector2::splat(0.72));
                    ignore_mouse(&card.clone().upcast());
                    self.options.push(option);
                }
            }
        }
        self.request = choice;
        let Some(request) = &self.request else { return };
        self.title.set_text(match request.kind {
            ChoiceKind::Scry => "窥隙 · 选1张入手",
            ChoiceKind::ExhaustHand if snapshot.ally.status.no_draw => {
                "焚念引灵 · 选1张消耗（本回合禁抽）"
            }
            ChoiceKind::ExhaustHand => "焚念引灵 · 选1张消耗",
        });
        for (id, option) in request.candidates.iter().zip(&mut self.options) {
            let mut card = option.get_node_as::<Control>("Preview");
            card_view::refresh(&mut card, b, b.card_kind(*id).unwrap());
            card.get_node_as::<TextureRect>("CardContainer/Highlight")
                .set_visible(self.selected == Some(*id));
            option.set_modulate(Color::WHITE);
        }
        self.confirm.set_disabled(self.selected.is_none());
        self.confirm.set_text(match request.kind {
            ChoiceKind::Scry => "确认入手",
            ChoiceKind::ExhaustHand => "确认消耗",
        });
    }
}
