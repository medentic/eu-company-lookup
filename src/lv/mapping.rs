use super::LvCompanyLookupResult;
use crate::{CompanyAddress, CompanyDetails, CompanyLookupResult, CompanyStatus};
pub(super) fn resolved_status(v: &LvCompanyLookupResult) -> Option<CompanyStatus> {
    let status = v
        .details
        .closed
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|_| CompanyStatus::Unknown);
    let closure = v
        .details
        .terminated
        .as_deref()
        .filter(|date| {
            jiff::civil::Date::strptime("%Y-%m-%d", date)
                .is_ok_and(|d| d.strftime("%Y-%m-%d").to_string() == *date)
                || jiff::civil::DateTime::strptime("%Y-%m-%dT%H:%M:%S", date)
                    .is_ok_and(|d| d.strftime("%Y-%m-%dT%H:%M:%S").to_string() == *date)
        })
        .map(|_| crate::CompanyStatus::Closed);
    let malformed_date =
        (v.details.terminated.is_some() && closure.is_none()).then_some(CompanyStatus::Unknown);
    malformed_date
        .or(closure)
        .or_else(|| super::lifecycle::status(&v.details))
        .or(status)
}

impl From<LvCompanyLookupResult> for CompanyLookupResult {
    fn from(v: LvCompanyLookupResult) -> Self {
        let registered_office = v
            .details
            .address
            .as_ref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| CompanyAddress {
                full_address_by_registry: Some(s.clone()),
                fields: Default::default(),
            });
        let legal_form = v.details.type_text.clone().filter(|s| !s.trim().is_empty());
        // The dataset uses a blank marker for no stated closure reason.
        // Preserve it in details.closed, but it is not a lifecycle status.
        let native_registry_status = v.details.closed.clone().filter(|s| !s.trim().is_empty());
        let resolved = resolved_status(&v);
        let registry_details = CompanyDetails::LatvianOpenData {
            native_registry_status,
            details: Box::new(v.details),
        };
        Self {
            country: "LV".into(),
            tax_id: v.tax_id.into(),
            company_name: v.company_name,
            source: registry_details.provider(),
            registry_details,
            registered_office,
            legal_form,
            status: resolved,
            fiscal_address: None,
            vat_registered: None,
            vat_id: None,
            registry_url: None,
            foreign_name: None,
        }
    }
}
