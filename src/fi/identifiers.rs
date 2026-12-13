use crate::LookupError;
use serde::Serialize;

/// Finnish business ID (Y-tunnus), including the hyphen.
/// Syntax only: seven ASCII digits, a hyphen and one digit; no checksum or registration claim.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct FiBusinessId(String);

impl FiBusinessId {
    /// Remove ASCII whitespace and check the supported business-code format.
    /// VAT-prefixed and personal tax identifiers are rejected.
    pub fn parse(value: &str) -> Result<Self, LookupError> {
        if value.len() > 64 || !value.is_ascii() {
            return Err(LookupError::from(crate::model::LookupFailure::InvalidInput));
        }
        let value: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        if value.len() != 9
            || value.as_bytes()[7] != b'-'
            || !value[..7].bytes().all(|b| b.is_ascii_digit())
            || !value.as_bytes()[8].is_ascii_digit()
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
    FiBusinessId,
    validate_fi_business_id_syntax,
    "Offline Finnish business-ID format check; no checksum or registration claim."
);
