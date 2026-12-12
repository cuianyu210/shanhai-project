//! Engine-side resource checks, kept outside the pure content schema.
use crate::content::{ContentCatalog, ContentError};
use godot::{
    classes::{AnimationPlayer, Node, Node2D, PackedScene, ResourceLoader, Sprite2D, Texture2D},
    prelude::*,
};

pub(crate) const REGRESSION_CLIP: &str = "defeat";

pub(crate) fn validate(catalog: &ContentCatalog) -> Result<(), ContentError> {
    let mut loader = ResourceLoader::singleton();
    for card in &catalog.cards {
        if loader
            .load(&card.portrait)
            .and_then(|v| v.try_cast::<Texture2D>().ok())
            .is_none()
        {
            return Err(ContentError(format!(
                "{}: cannot load portrait {}",
                card.id, card.portrait
            )));
        }
    }
    let mut scenes: Vec<(&str, Vec<&str>)> = catalog
        .stages
        .iter()
        .map(|s| {
            (
                s.presentation.scene.as_str(),
                s.presentation
                    .animations
                    .iter()
                    .map(String::as_str)
                    .collect(),
            )
        })
        .collect();
    for e in &catalog.encounters {
        if let Some(scene) = &e.regression_scene {
            scenes.push((scene, vec!["idle", "hit", REGRESSION_CLIP]));
        }
    }
    for (path, clips) in scenes {
        let scene = loader
            .load(path)
            .and_then(|v| v.try_cast::<PackedScene>().ok())
            .ok_or_else(|| ContentError(format!("cannot load scene {path}")))?;
        let root: Gd<Node> = scene
            .instantiate()
            .ok_or_else(|| ContentError(format!("cannot instantiate {path}")))?;
        let animator = root
            .get_node_or_null("Animator")
            .and_then(|n| n.try_cast::<AnimationPlayer>().ok());
        if root.clone().try_cast::<Node2D>().is_err()
            || root
                .get_node_or_null("Sprite")
                .and_then(|n| n.try_cast::<Sprite2D>().ok())
                .is_none()
        {
            root.free();
            return Err(ContentError(format!(
                "{path}: expected Node2D with Sprite2D child"
            )));
        }
        let missing = clips
            .into_iter()
            .find(|clip| animator.as_ref().is_none_or(|a| !a.has_animation(*clip)));
        root.free();
        if let Some(clip) = missing {
            return Err(ContentError(format!("{path}: missing animation {clip}")));
        }
    }
    Ok(())
}
