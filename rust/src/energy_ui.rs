//! Resource-orb feedback owns its state and never changes combat.
use godot::{
    classes::{Control, Label, TextureRect},
    prelude::*,
};
pub(crate) struct EnergyUi {
    energy: Gd<Label>,
    energy_display: Gd<Control>,
    energy_orb: Gd<TextureRect>,
    energy_flow: Gd<TextureRect>,
    previous_energy: Option<u8>,
    energy_gain_pulse: f32,
    energy_spend_pulse: f32,
    energy_feedback: f32,
}
impl EnergyUi {
    pub fn new(hud: &Gd<Control>) -> Self {
        Self {
            energy: hud.get_node_as("EnergyDisplay/EnergyCounter"),
            energy_display: hud.get_node_as("EnergyDisplay"),
            energy_orb: hud.get_node_as("EnergyDisplay/Icon"),
            energy_flow: hud.get_node_as("EnergyDisplay/Flow"),
            previous_energy: None,
            energy_gain_pulse: 0.,
            energy_spend_pulse: 0.,
            energy_feedback: 0.,
        }
    }
    pub fn reset(&mut self) {
        self.previous_energy = None;
        self.energy_gain_pulse = 0.;
        self.energy_spend_pulse = 0.;
        self.energy_feedback = 0.;
    }
    pub fn reject(&mut self) {
        self.energy_feedback = 0.65;
    }
    pub fn feedback_remaining(&self) -> f32 {
        self.energy_feedback
    }
    pub fn tick(&mut self, dt: f32) {
        self.energy_feedback = (self.energy_feedback - dt).max(0.);
        let pulse = if self.energy_feedback > 0. {
            (self.energy_feedback * 18.).sin().abs()
        } else {
            0.
        };
        self.energy_display.set_modulate(Color::from_rgb(
            1. + pulse,
            1. - pulse * 0.55,
            1. - pulse * 0.5,
        ));
    }
    pub fn refresh(&mut self, available: u8, dt: f32) {
        self.energy.set_text(&format!("{}", available));
        if let Some(previous) = self.previous_energy {
            if available > previous {
                self.energy_gain_pulse = 0.55;
            }
            if available < previous {
                self.energy_spend_pulse = 0.25;
            }
        }
        self.previous_energy = Some(available);
        self.energy_gain_pulse = (self.energy_gain_pulse - dt).max(0.);
        self.energy_spend_pulse = (self.energy_spend_pulse - dt).max(0.);
        let empty = available == 0;
        let gain = self.energy_gain_pulse / 0.55;
        let spend = self.energy_spend_pulse / 0.25;
        self.energy_orb.set_modulate(if empty {
            Color::from_rgb(0.32, 0.38, 0.42)
        } else {
            Color::from_rgb(1. + gain * 0.25, 1. + gain * 0.5, 1. + gain * 0.4)
        });
        self.energy.add_theme_color_override(
            "font_color",
            if empty {
                Color::from_rgb(0.94, 0.52, 0.59)
            } else {
                Color::from_rgb(1., 0.96, 0.82)
            },
        );
        let rotation = self.energy_flow.get_rotation() + dt * if empty { 0.08 } else { 0.35 };
        self.energy_flow.set_rotation(rotation);
        self.energy_flow.set_modulate(Color::from_rgba(
            1.,
            1.,
            1.,
            if empty {
                0.08
            } else {
                0.4 + gain * 0.6 - spend * 0.2
            },
        ));
        self.energy_flow
            .set_scale(Vector2::splat(1. + gain * 0.12 - spend * 0.04));
    }
}
