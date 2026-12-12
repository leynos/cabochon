//! Explain the exact reads and compute a provisional result without publishing.
use cabochon_store::Project;

use super::{Address, Consent, Definition, Selection};
use crate::Result;

impl Selection {
    /// Keep the object key distinct from its positional or named selector.
    pub(super) fn label(&self, method: &str) -> String {
        let key = String::from(self.id);
        let argument = match &self.address {
            Address::Cell { row, column } => format!("position ({row}, {column})"),
            Address::Entity { name } | Address::Vertex { name } => format!("entity {name:?}"),
            Address::Balance => String::from("GBP"),
            Address::Image => String::from("image"),
        };
        format!(
            "{} · {method} · {argument}",
            key.chars().take(8).collect::<String>()
        )
    }
}

impl Definition {
    /// Recheck the submitted expression at publication even after a successful preview.
    pub(crate) fn preview(&self, p: &Project, consent: &Consent) -> Result<String> {
        let candidate = self.evaluate(p, consent)?;
        candidate.rights.check()?;
        Ok(format!("Preview · {} {}", candidate.result, self.unit()?))
    }
}

#[cfg(test)]
mod tests {
    //! Reusing the same definition cannot reinstate withdrawn preview authority.
    use pretty_assertions::assert_eq;
    use rstest::rstest;
    use serde_json::json;

    use super::{Consent, Definition, Project};

    #[rstest]
    #[case("cell",json!({"kind":"cell","row":1,"column":0}),"position (1, 0)")]
    #[case("balance",json!({"kind":"balance"}),"GBP")]
    #[case("image",json!({"kind":"image"}),"image")]
    fn label(
        #[case] method: &str,
        #[case] address: serde_json::Value,
        #[case] expected: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let selection: super::Selection =
            serde_json::from_value(json!({"id":"ab".repeat(16),"address":address}))?;
        assert_eq!(
            selection.label(method),
            format!("abababab · {method} · {expected}"),
            "named source"
        );
        Ok(())
    }

    #[rstest]
    fn preview() -> Result<(), Box<dyn std::error::Error>> {
        let key = "01".repeat(16);
        let p = Project::import(include_bytes!("../../tests/sterling.project"))?;
        let definition: Definition = serde_json::from_value(
            json!({"expression":"a * 2","sources":[{"id":key,"address":{"kind":"balance"}}]}),
        )?;
        let consent = Consent::parse(std::iter::once(key.into()))?;
        assert_eq!(
            definition.preview(&p, &consent)?,
            "Preview · 2500 GBP hundredths",
            "typed preview"
        );
        let fresh = Consent::parse(std::iter::empty())?;
        assert_eq!(
            definition.preview(&p, &fresh).is_err(),
            true,
            "preview after restart"
        );
        Ok(())
    }
}
