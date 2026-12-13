use crate::LookupError;
use serde::Serialize;

/// Bulgarian business identifier (ЕИК/code under BULSTAT), without a VAT prefix.
/// Syntax only: nine or thirteen ASCII digits; no checksum or registration claim.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct BgBusinessId(String);

impl BgBusinessId {
    /// Remove ASCII whitespace and check the supported business-code format.
    /// Personal identifiers (ten digits) and prefixed VAT IDs are rejected.
    pub fn parse(value: &str) -> Result<Self, LookupError> {
        if value.len() > 64 || !value.is_ascii() {
            return Err(LookupError::from(crate::model::LookupFailure::InvalidInput));
        }
        let value: String = value.chars().filter(|c| !c.is_ascii_whitespace()).collect();
        if !matches!(value.len(), 9 | 13) || !value.bytes().all(|b| b.is_ascii_digit()) {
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
    BgBusinessId,
    validate_bg_business_id_syntax,
    "Offline format check shared by Commercial Register and BULSTAT lookups."
);
