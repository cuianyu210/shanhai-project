//! Shared geometry and scroll styling for full-card grids.
use godot::{
    classes::control::{MouseFilter, SizeFlags},
    classes::scroll_container::ScrollMode,
    classes::{Control, GridContainer, ScrollContainer, StyleBoxFlat},
    prelude::*,
};
pub const CELL_SIZE: Vector2 = Vector2::new(264., 356.);
pub const CARD_CENTER: Vector2 = Vector2::new(132., 172.);
pub const CARD_SCALE: f32 = 0.72;
pub fn columns(width: f32) -> i32 {
    ((width - 24. + 18.) / 282.).floor().max(1.) as i32
}
pub fn create(
    panel: &mut Gd<Control>,
    mouse_filter: MouseFilter,
    wheel_speed: bool,
) -> (Gd<ScrollContainer>, Gd<GridContainer>) {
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
    grid.set_mouse_filter(mouse_filter);
    grid.add_theme_constant_override("h_separation", 18);
    grid.add_theme_constant_override("v_separation", 18);
    scroll.add_child(&grid);
    let mut bar = scroll
        .get_v_scroll_bar()
        .expect("ScrollContainer vertical bar");
    if wheel_speed {
        bar.add_theme_constant_override("scroll_speed", 90);
    }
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
    (scroll, grid)
}
