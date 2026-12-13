use crate::LookupError;
use serde::Serialize;

/// Romanian business tax identifier (CUI), without the RO VAT prefix.
/// Syntax only: two to ten ASCII digits; no checksum or registration claim.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct RoBusinessId(String);

impl RoBusinessId {
    /// Remove ASCII whitespace and check the supported business-code format.
    /// Personal identifiers (thirteen digits) and prefixed VAT IDs are rejected.
    pub fn parse(value: &str) -> Result<Self, LookupError> {
        if value.len() > 64 || !value.is_ascii() {
            return Err(LookupError::from(crate::model::LookupFailure::InvalidInput));
        }
        let value: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        if !(2..=10).contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_digit()) {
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
    RoBusinessId,
    validate_ro_business_id_syntax,
    "Offline CUI format check; no checksum or registration claim."
);
