use crate::LookupError;
use serde::Serialize;

/// Austrian Firmenbuch number, without a label or VAT prefix.
/// Syntax only: one to six ASCII digits followed by one letter; no checksum or registration claim.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct AtBusinessId(String);

impl AtBusinessId {
    /// Remove ASCII whitespace and check the supported business-code format.
    /// VAT-prefixed and personal tax identifiers are rejected.
    pub fn parse(value: &str) -> Result<Self, LookupError> {
        if value.len() > 64 || !value.is_ascii() {
            return Err(LookupError::from(crate::model::LookupFailure::InvalidInput));
        }
        let value: String = value
            .chars()
            .filter(|c| !c.is_ascii_whitespace())
            .collect::<String>()
            .to_ascii_uppercase();
        if !(2..=7).contains(&value.len())
            || !value.as_bytes()[..value.len() - 1]
                .iter()
                .all(u8::is_ascii_digit)
            || !value.as_bytes()[value.len() - 1].is_ascii_alphabetic()
        {
            return Err(LookupError::from(crate::model::LookupFailure::InvalidInput));
        }
        Ok(Self(value))
    }

    /// Normalized code with leading zeroes retained.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

crate::model::impl_national_id_traits!(
    AtBusinessId,
    validate_at_business_id_syntax,
    "Offline Firmenbuch format check; no checksum or registration claim."
);
