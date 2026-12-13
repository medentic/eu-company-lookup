use super::*;
use crate::RegistryFailure;
use scraper::{Html, Selector};
use std::sync::LazyLock;

macro_rules! static_selector {
    ($name:ident, $css:literal) => {
        static $name: LazyLock<Selector> =
            LazyLock::new(|| Selector::parse($css).expect("static selector"));
    };
}
static_selector!(SEL_COMPANY, "div.company");
static_selector!(SEL_H1, "h1");
static_selector!(SEL_TABLE, "table");
static_selector!(SEL_THEAD_TH, "thead th");
static_selector!(SEL_TBODY_TR, "tbody tr");
static_selector!(SEL_TD, "td");
static_selector!(SEL_SUBTITLE, "h2.subtitle");

pub(super) fn decode(
    bytes: &[u8],
    id: &IsBusinessId,
) -> Result<IsCompanyLookupResult, RegistryFailure> {
    let raw = std::str::from_utf8(bytes).map_err(|_| RegistryFailure::UnexpectedResponse)?;
    let html = Html::parse_document(raw);
    let boxes: Vec<_> = html.select(&SEL_COMPANY).collect();
    if boxes.len() != 1 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let page = boxes[0];
    let headings: Vec<_> = page.select(&SEL_H1).collect();
    if headings.len() != 1 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let heading = headings[0].text().collect::<String>();
    let suffix = format!(" ({})", id.as_str());
    let name = heading
        .trim()
        .strip_suffix(&suffix)
        .ok_or(RegistryFailure::MismatchedResponse)?
        .trim();
    if name.is_empty() {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let mut matches = Vec::new();
    for table in page.select(&SEL_TABLE) {
        let headers: Vec<_> = table
            .select(&SEL_THEAD_TH)
            .map(|e| e.text().collect::<String>().trim().to_owned())
            .collect();
        if headers == ["Póstfang", "Lögheimili", "Sveitarfélag", "Rekstrarform"] {
            matches.push(table)
        }
    }
    if matches.len() != 1 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let rows: Vec<_> = matches[0].select(&SEL_TBODY_TR).collect();
    if rows.len() != 1 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let cells: Vec<_> = rows[0].select(&SEL_TD).collect();
    if cells.len() != 4 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let form: Vec<_> = cells[3]
        .text()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let subtitles: Vec<_> = page
        .select(&SEL_SUBTITLE)
        .filter(|e| {
            e.text()
                .collect::<String>()
                .trim_start()
                .starts_with("Stofnað/Skráð:")
        })
        .collect();
    if subtitles.len() > 1 {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    let registration_text = subtitles.first().map(|e| e.text().collect::<String>());
    let details = IsCompanyDetails {
        registration_overview: None,
        kennitala: id.to_string(),
        registration_text,
        postal_address: cells[0].text().collect(),
        legal_address: cells[1].text().collect(),
        municipality_text: cells[2].text().collect(),
        legal_form_text: cells[3].text().collect(),
        legal_form_code: (form.len() == 2).then(|| form[0].to_owned()),
        legal_form_description: (form.len() == 2).then(|| form[1].to_owned()),
    };
    Ok(IsCompanyLookupResult {
        tax_id: id.clone(),
        company_name: name.to_owned(),
        details,
    })
}
