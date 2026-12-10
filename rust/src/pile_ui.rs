use crate::{
    card_view,
    combat::{BattleResult, DemoCombat},
    presentation::{ignore_mouse, rect, text},
};
use godot::{
    classes::control::{MouseFilter, SizeFlags},
    classes::scroll_container::ScrollMode,
    classes::{
        Button, Control, GridContainer, Label, Node, PackedScene, Panel, ScrollContainer,
        StyleBoxFlat, Texture2D, TextureRect,
    },
    prelude::*,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PileKind {
    Draw,
    Discard,
}

pub struct PileUi {
    pub root: Gd<Control>,
    panel: Gd<Panel>,
    scroll: Gd<ScrollContainer>,
    grid: Gd<GridContainer>,
    count: Gd<Label>,
    icon: Gd<TextureRect>,
    close_button: Gd<Button>,
    cards: Vec<(u64, Gd<Control>, Gd<Control>)>,
    card_scene: Gd<PackedScene>,
    kind: Option<PileKind>,
    reset_scroll: bool,
}

impl PileUi {
    pub fn new(stage: &mut Gd<Control>, owner: &Gd<Node2D>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("PileInspector");
        root.set_size(Vector2::new(1600., 900.));
        root.set_z_index(240);
        root.set_mouse_filter(MouseFilter::STOP);
        stage.add_child(&root);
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

        let mut icon = TextureRect::new_alloc();
        icon.set_name("Icon");
        icon.set_position(Vector2::new(28., 18.));
        icon.set_size(Vector2::splat(38.));
        icon.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
        icon.set_mouse_filter(MouseFilter::IGNORE);
        panel.add_child(&icon);
        let count = text(
            &mut panel.clone().upcast(),
            "Count",
            "0",
            Vector2::new(70., 18.),
            Vector2::new(65., 38.),
            26,
        );
        let mut close_button = Button::new_alloc();
        close_button.set_name("Close");
        close_button.set_text("×");
        close_button.set_size(Vector2::new(48., 48.));
        close_button.add_theme_font_size_override("font_size", 30);
        close_button.set_focus_mode(godot::classes::control::FocusMode::NONE);
        close_button.connect("pressed", &owner.callable("on_pile_close"));
        panel.add_child(&close_button);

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
        grid.add_theme_constant_override("h_separation", 18);
        grid.add_theme_constant_override("v_separation", 18);
        grid.set_mouse_filter(MouseFilter::IGNORE);
        scroll.add_child(&grid);

        let mut bar = scroll
            .get_v_scroll_bar()
            .expect("ScrollContainer has vertical bar");
        bar.add_theme_constant_override("scroll_speed", 90);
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
        root.hide();
        Self {
            root,
            panel,
            scroll,
            grid,
            count,
            icon,
            close_button,
            cards: vec![],
            card_scene: load("res://scenes/cards/card.tscn"),
            kind: None,
            reset_scroll: false,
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
        self.close_button
            .set_position(Vector2::new(width - 70., 14.));
        // Theme padding can make the close button taller than its requested size.
        let scroll_top = (14. + self.close_button.get_size().y + 12.).max(72.);
        let scroll_size = Vector2::new(width - 48., height - scroll_top - 22.);
        self.scroll.set_position(Vector2::new(24., scroll_top));
        self.scroll.set_size(scroll_size);
        let columns = ((scroll_size.x - 24. + 18.) / 282.).floor().max(1.) as i32;
        if self.grid.get_columns() != columns {
            self.grid.set_columns(columns);
        }
    }

    pub fn is_open(&self) -> bool {
        self.kind.is_some()
    }
    pub fn toggle(&mut self, kind: PileKind) {
        if self.kind == Some(kind) {
            self.close();
        } else {
            self.kind = Some(kind);
            self.reset_scroll = true;
            self.icon.set_texture(&load::<Texture2D>(match kind {
                PileKind::Draw => "res://images/status/draw.svg",
                PileKind::Discard => "res://images/status/discard.svg",
            }));
        }
    }
    pub fn close(&mut self) {
        self.kind = None;
        self.root.hide();
    }

    pub fn update(&mut self, b: &DemoCombat) {
        let Some(kind) = self.kind else { return };
        let s = b.snapshot();
        if s.choice_locked || s.battle_result != BattleResult::InProgress || s.evolution_active {
            self.close();
            return;
        }
        let mut ids = match kind {
            PileKind::Draw => s.zones.draw_pile,
            PileKind::Discard => s.zones.discard_pile,
        };
        if kind == PileKind::Draw {
            ids.sort_by_key(|id| (b.card_kind(*id).unwrap(), *id));
        }
        if !self
            .cards
            .iter()
            .map(|(id, _, _)| *id)
            .eq(ids.iter().copied())
        {
            for (_, mut cell, _) in self.cards.drain(..) {
                self.grid.remove_child(&cell);
                cell.queue_free();
            }
            for id in &ids {
                let mut cell = Control::new_alloc();
                cell.set_name(&format!("Slot{id}"));
                cell.set_custom_minimum_size(Vector2::new(264., 356.));
                cell.set_mouse_filter(MouseFilter::IGNORE);
                self.grid.add_child(&cell);
                let mut card = self.card_scene.instantiate_as::<Control>();
                card.set_name("Card");
                cell.add_child(&card);
                card.set_position(Vector2::new(132., 172.));
                card.set_scale(Vector2::splat(0.72));
                ignore_mouse(&card.clone().upcast::<Node>());
                self.cards.push((*id, cell, card));
            }
        }
        for (id, _, card) in &mut self.cards {
            card_view::refresh(card, b, b.card_kind(*id).unwrap());
        }
        self.count.set_text(&ids.len().to_string());
        self.root.show();
        if self.reset_scroll {
            self.scroll.set_v_scroll(0);
            self.reset_scroll = false;
        }
    }
}
