//! Shared Godot constructors; no battle state or input policy.
use godot::{
    classes::control::MouseFilter,
    classes::{Button, ColorRect, Control, Label, Node, RichTextLabel},
    global::HorizontalAlignment,
    prelude::*,
};

pub(crate) fn text(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    font: i32,
) -> Gd<Label> {
    let mut label = Label::new_alloc();
    label.set_name(name);
    label.set_text(value);
    label.set_position(pos);
    label.set_size(size);
    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    label.set_mouse_filter(MouseFilter::IGNORE);
    label.add_theme_font_size_override("font_size", font);
    label.add_theme_color_override("font_color", Color::from_html("#f4dfaf").unwrap());
    label.add_theme_color_override("font_shadow_color", Color::from_html("#142a2c").unwrap());
    label.add_theme_constant_override("shadow_offset_y", 2);
    parent.add_child(&label);
    label
}
pub(crate) fn rect(
    parent: &mut Gd<Node>,
    pos: Vector2,
    size: Vector2,
    color: Color,
) -> Gd<ColorRect> {
    let mut node = ColorRect::new_alloc();
    node.set_position(pos);
    node.set_size(size);
    node.set_color(color);
    node.set_mouse_filter(MouseFilter::IGNORE);
    parent.add_child(&node);
    node
}
pub(crate) fn ignore_mouse(node: &Gd<Node>) {
    if let Ok(mut c) = node.clone().try_cast::<Control>() {
        c.set_mouse_filter(MouseFilter::IGNORE);
    }
    for child in node.get_children().iter_shared() {
        ignore_mouse(&child);
    }
}
pub(crate) fn button(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    callback: &Callable,
) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_name(name);
    b.set_text(value);
    b.set_position(pos);
    b.set_size(size);
    b.add_theme_font_size_override("font_size", 18);
    b.set_z_index(180);
    parent.add_child(&b);
    b.connect("pressed", callback);
    b
}

pub(crate) fn symbol(key: &str, size: i32) -> String {
    format!("[img={size}x{size}]res://images/status/{key}.svg[/img]")
}

pub(crate) fn rich(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    font: i32,
) -> Gd<RichTextLabel> {
    let mut r = RichTextLabel::new_alloc();
    r.set_name(name);
    r.set_position(pos);
    r.set_size(size);
    r.set_use_bbcode(true);
    r.set_text(value);
    r.set_scroll_active(false);
    r.set_mouse_filter(MouseFilter::PASS);
    r.add_theme_font_size_override("normal_font_size", font);
    parent.add_child(&r);
    r
}
