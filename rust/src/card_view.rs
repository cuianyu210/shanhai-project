//! One rendering path for hand, choices and pile inspection. Hover never edits text.
use crate::{cards::CardKind, combat::DemoCombat};
use godot::{
    classes::{Control, Label, RichTextLabel, Texture2D, TextureRect},
    prelude::*,
};

pub fn refresh(card: &mut Gd<Control>, battle: &DemoCombat, kind: CardKind) {
    card.get_node_as::<Label>("CardContainer/TitleLabel")
        .set_text(kind.name());
    card.get_node_as::<Label>("CardContainer/TypePlaque/TypeLabel")
        .set_text(kind.category());
    card.get_node_as::<Label>("CardContainer/TypePlaque/TypeLabel")
        .show();
    let mut body = card.get_node_as::<RichTextLabel>("CardContainer/DescriptionLabel");
    body.add_theme_font_size_override("normal_font_size", 20);
    body.add_theme_constant_override("line_separation", 3);
    body.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
    let text = highlight_damage_change(
        battle.card_text(kind),
        battle.card_damage_preview(kind),
        battle.card_damage_change(kind),
    );
    body.set_text(&format!("[center]{text}[/center]"));
    card.get_node_as::<TextureRect>("CardContainer/PortraitCanvasGroup/Portrait")
        .set_texture(&load::<Texture2D>(&format!(
            "res://images/cards/portraits/{}{}.svg",
            if kind.upgraded(battle.stage()) {
                "stage2/"
            } else {
                ""
            },
            kind as u8
        )));
    let skin = if kind.is_attack() { "attack" } else { "skill" };
    card.get_node_as::<TextureRect>("CardContainer/Frame")
        .set_texture(&load::<Texture2D>(&format!(
            "res://images/cards/default/frame_{skin}.svg"
        )));
    card.get_node_as::<TextureRect>("CardContainer/TitleBanner")
        .set_texture(&load::<Texture2D>(&format!(
            "res://images/cards/default/banner_{skin}.svg"
        )));
    let mut cost = card.get_node_as::<TextureRect>("CardContainer/EnergyIcon");
    cost.set_size(Vector2::splat(68.));
    cost.set_texture(&load::<Texture2D>("res://images/status/energy_orb.svg"));
    let mut number = cost.get_node_as::<Label>("EnergyLabel");
    number.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::TOP_LEFT);
    number.set_position(Vector2::new(8., 4.));
    number.set_size(Vector2::new(52., 60.));
    number.add_theme_font_size_override("font_size", 34);
    number.add_theme_color_override("font_shadow_color", Color::TRANSPARENT_BLACK);
    number.add_theme_color_override("font_outline_color", Color::from_rgb(0.025, 0.06, 0.08));
    number.add_theme_constant_override("outline_size", 2);
    number.set_text(&kind.cost().to_string());
}

fn highlight_damage_change(text: String, preview: i32, change: i32) -> String {
    if change == 0 {
        return text;
    }
    let original = format!("{preview} 点伤害");
    let color = if change > 0 {
        "#287B61" // Jade: strengthened damage.
    } else {
        "#A9474C" // Cinnabar: weakened damage.
    };
    let marked = format!("[color={color}]{preview}[/color] 点伤害");
    text.replacen(&original, &marked, 1)
}

#[cfg(test)]
mod tests {
    use super::highlight_damage_change;

    #[test]
    fn only_modified_damage_number_gets_a_directional_color() {
        let unchanged = "造成 9 点伤害。\n施加 1 次易伤。".to_string();
        assert_eq!(
            highlight_damage_change(unchanged.clone(), 9, 0),
            unchanged,
            "unchanged damage keeps the normal card color"
        );
        assert_eq!(
            highlight_damage_change("造成 12 点伤害。\n施加 1 次易伤。".to_string(), 12, 3),
            "造成 [color=#287B61]12[/color] 点伤害。\n施加 1 次易伤。"
        );
        assert_eq!(
            highlight_damage_change("造成 6 点伤害。\n施加 1 次易伤。".to_string(), 6, -3),
            "造成 [color=#A9474C]6[/color] 点伤害。\n施加 1 次易伤。"
        );
        assert_eq!(
            highlight_damage_change("造成 0 点伤害。\n随后抽 1 张牌。".to_string(), 0, -3),
            "造成 [color=#A9474C]0[/color] 点伤害。\n随后抽 1 张牌。"
        );
    }
}
