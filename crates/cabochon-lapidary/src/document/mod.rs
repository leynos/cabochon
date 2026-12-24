//! Version dispatch and typed failures at the scene interchange boundary.

use crate::scene::{Scene, SceneError};

mod wire;

/// Upper bound on UTF-8 input. Escaping 16 MiB of control characters takes
/// 96 MiB, leaving space for element metadata and encoded origin labels.
const MAX_BYTES: usize = 128 * 1024 * 1024;

/// A scene could not be exported.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SceneEncodeError {
    /// A structural error in the source.
    #[error(transparent)]
    Invalid(#[from] SceneError),
    /// Unexpected failure in the JSON writer.
    #[error("scene serialization failed")]
    Serialization,
}

/// A scene could not be imported. Diagnostics never include source bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SceneDecodeError {
    /// Input exceeds the interchange limit.
    #[error("scene document exceeds the byte limit")]
    TooLarge,
    /// No decoder exists for this version.
    #[error("unsupported scene version {0}")]
    UnsupportedVersion(u32),
    /// Invalid JSON, schema, binary encoding or coordinate.
    #[error("malformed scene document")]
    Malformed,
    /// Syntactically correct scene with invalid references or dimensions.
    #[error(transparent)]
    Invalid(#[from] SceneError),
}

/// JSON interchange for independently authored scenes.
///
/// # Examples
///
/// ```
/// use cabochon_lapidary::{Emu, Point, Rect, SceneDocument, scene::Scene};
/// let side = Emu::from_points(72)?;
/// let scene = Scene::blank(Rect::new(Point::ORIGIN, Point { x: side, y: side })?);
/// let text = SceneDocument::encode(&scene)?;
/// assert_eq!(SceneDocument::decode(&text)?, scene, "scene changed");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct SceneDocument;

impl SceneDocument {
    /// Export a validated scene as compact version 1 JSON. See [`Self`].
    ///
    /// # Parameters
    ///
    /// - `scene`: The scene to validate and export.
    ///
    /// # Returns
    ///
    /// One compact JSON document in format version 1.
    ///
    /// # Errors
    ///
    /// Returns a validation or serialization error.
    pub fn encode(scene: &Scene) -> Result<String, SceneEncodeError> {
        scene.validate()?;
        let document = wire::Document {
            version: 1,
            scene: wire::Page::from(scene),
        };
        serde_json::to_string(&document).map_err(|_| SceneEncodeError::Serialization)
    }

    /// Import a scene and check its expanded tree. See [`Self`].
    ///
    /// # Parameters
    ///
    /// - `text`: The JSON document, at most 128 MiB of UTF-8.
    ///
    /// # Returns
    ///
    /// The validated scene.
    ///
    /// # Errors
    ///
    /// Rejects oversized input, unsupported versions, malformed documents
    /// and structurally invalid content.
    pub fn decode(text: &str) -> Result<Scene, SceneDecodeError> {
        if text.len() > MAX_BYTES {
            return Err(SceneDecodeError::TooLarge);
        }
        let envelope: wire::Envelope<'_> =
            serde_json::from_str(text).map_err(|_| SceneDecodeError::Malformed)?;
        if envelope.version != 1 {
            return Err(SceneDecodeError::UnsupportedVersion(envelope.version));
        }
        let page: wire::Page =
            serde_json::from_str(envelope.scene.get()).map_err(|_| SceneDecodeError::Malformed)?;
        let scene = Scene::try_from(page)?;
        scene.validate()?;
        Ok(scene)
    }
}
