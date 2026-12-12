//! One rendering path for hand, choices and pile inspection. Hover never edits text.
use crate::{
    cards::{CardKind, GrowthStage},
    combat::DemoCombat,
};
use godot::{
    classes::{Control, Label, RichTextLabel, Texture2D, TextureRect},
    prelude::*,
};

/// Cached bindings for a single card face. Layout and resources are initialized once.
pub(crate) struct CardFace {
    kind: CardKind,
    stage: Option<GrowthStage>,
    body: Gd<RichTextLabel>,
    portrait: Gd<TextureRect>,
    text: String,
}
impl CardFace {
    pub fn new(card: &mut Gd<Control>, battle: &DemoCombat, kind: CardKind) -> Self {
        card.get_node_as::<Label>("CardContainer/TitleLabel")
            .set_text(battle.display_name(kind));
        card.get_node_as::<Label>("CardContainer/TypePlaque/TypeLabel")
            .set_text(kind.category());
        card.get_node_as::<Label>("CardContainer/TypePlaque/TypeLabel")
            .show();
        let mut body = card.get_node_as::<RichTextLabel>("CardContainer/DescriptionLabel");
        body.add_theme_font_size_override("normal_font_size", 20);
        body.add_theme_constant_override("line_separation", 3);
        body.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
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
        let mut face = Self {
            kind,
            stage: None,
            body,
            portrait: card.get_node_as("CardContainer/PortraitCanvasGroup/Portrait"),
            text: String::new(),
        };
        face.refresh(battle);
        face
    }
    pub fn refresh(&mut self, battle: &DemoCombat) {
        let kind = self.kind;
        if self.stage != Some(battle.stage()) {
            let path = battle
                .presentation_card(kind)
                .map(|c| c.portrait.clone())
                .unwrap_or_else(|| {
                    format!(
                        "res://images/cards/portraits/{}{}.svg",
                        if kind.upgraded(battle.stage()) {
                            "stage2/"
                        } else {
                            ""
                        },
                        kind.asset_id()
                    )
                });
            self.portrait.set_texture(&load::<Texture2D>(&path));
            if battle.presentation_card(kind).is_some() {
                self.portrait.set_texture_filter(
                    godot::classes::canvas_item::TextureFilter::LINEAR_WITH_MIPMAPS,
                );
            }
            let foil = battle
                .duel
                .as_ref()
                .map(|b| b.stage().presentation.foil.as_str())
                .unwrap_or("");
            if kind.content().is_some() && matches!(foil, "gold" | "rainbow") {
                let mut material = godot::classes::ShaderMaterial::new_gd();
                material.set_shader(&load::<godot::classes::Shader>(
                    "res://shaders/card_foil.gdshader",
                ));
                material.set_shader_parameter("rainbow", &(foil == "rainbow").to_variant());
                self.portrait.set_material(&material);
            } else {
                self.portrait
                    .set_material(Gd::<godot::classes::Material>::null_arg());
            }
            self.stage = Some(battle.stage());
        }
        let text = format!(
            "[center]{}[/center]",
            battle.card_description(kind).render(true)
        );
        if self.text != text {
            self.body.set_text(&text);
            self.text = text;
        }
    }
}
