//! National identity, discovery and disabled-operation consumer contracts.
use eu_company_lookup::{
    BusinessId, Client, ClientBuilder, CompanyDetails, IdentifierScheme, LookupError, Operation,
    Provider,
};

struct NationalContract {
    country: &'static str,
    padded_lower: &'static str,
    scheme: IdentifierScheme,
    sample_id: &'static str,
    provider: Provider,
}

const CONTRACTS: &[NationalContract] = &[
    NationalContract {
        country: "AT",
        padded_lower: " at ",
        scheme: IdentifierScheme::AtBusinessId,
        sample_id: "00123A",
        provider: Provider::AustrianFirmenbuch,
    },
    NationalContract {
        country: "BE",
        padded_lower: " be ",
        scheme: IdentifierScheme::BeBusinessId,
        sample_id: "0012345678",
        provider: Provider::BelgianNbb,
    },
    NationalContract {
        country: "CZ",
        padded_lower: " cz ",
        scheme: IdentifierScheme::CzBusinessId,
        sample_id: "00123456",
        provider: Provider::CzechAres,
    },
    NationalContract {
        country: "EE",
        padded_lower: " ee ",
        scheme: IdentifierScheme::EeBusinessId,
        sample_id: "00123456",
        provider: Provider::EstonianRik,
    },
    NationalContract {
        country: "FI",
        padded_lower: " fi ",
        scheme: IdentifierScheme::FiBusinessId,
        sample_id: "0012345-6",
        provider: Provider::FinnishPrh,
    },
    NationalContract {
        country: "FR",
        padded_lower: " fr ",
        scheme: IdentifierScheme::FrBusinessId,
        sample_id: "001234567",
        provider: Provider::FrenchRechercheEntreprises,
    },
    NationalContract {
        country: "GR",
        padded_lower: " gr ",
        scheme: IdentifierScheme::GrBusinessId,
        sample_id: "001234567890",
        provider: Provider::GreekGemi,
    },
    NationalContract {
        country: "IE",
        padded_lower: " ie ",
        scheme: IdentifierScheme::IeBusinessId,
        sample_id: "0123456",
        provider: Provider::IrishCro,
    },
    NationalContract {
        country: "IS",
        padded_lower: " is ",
        scheme: IdentifierScheme::IsBusinessId,
        sample_id: "4101000000",
        provider: Provider::IcelandicSkatturinn,
    },
    NationalContract {
        country: "LT",
        padded_lower: " lt ",
        scheme: IdentifierScheme::LtBusinessId,
        sample_id: "001234567",
        provider: Provider::LithuanianJar,
    },
    NationalContract {
        country: "LV",
        padded_lower: " lv ",
        scheme: IdentifierScheme::LvBusinessId,
        sample_id: "00123456789",
        provider: Provider::LatvianOpenData,
    },
    NationalContract {
        country: "NO",
        padded_lower: " no ",
        scheme: IdentifierScheme::NoBusinessId,
        sample_id: "001234567",
        provider: Provider::NorwegianBrreg,
    },
    NationalContract {
        country: "PL",
        padded_lower: " pl ",
        scheme: IdentifierScheme::PlBusinessId,
        sample_id: "0001234567",
        provider: Provider::PolishKrs,
    },
    NationalContract {
        country: "SK",
        padded_lower: " sk ",
        scheme: IdentifierScheme::SkBusinessId,
        sample_id: "00123456",
        provider: Provider::SlovakRuz,
    },
];

#[test]
fn national_identities_and_offline_discovery_agree() {
    let catalog = eu_company_lookup::capabilities();
    let _type_check: Option<CompanyDetails> = None;
    for contract in CONTRACTS {
        let id = BusinessId::parse(contract.country, contract.scheme, contract.sample_id).unwrap();
        assert_eq!(id.as_str(), contract.sample_id);
        assert!(BusinessId::parse("RO", contract.scheme, contract.sample_id).is_err());
        assert!(Client::SUPPORTED_COMPANY_COUNTRIES.contains(&contract.country));
        let provider = catalog
            .iter()
            .find(|c| c.country_code == contract.country)
            .unwrap()
            .providers
            .iter()
            .find(|p| p.provider == contract.provider)
            .unwrap();
        assert!(provider.supports(Operation::LookupCompany, contract.scheme));
    }
}

#[tokio::test]
async fn disabled_national_lookups_fail_before_validation() {
    let client = ClientBuilder::empty().build().unwrap();
    let enabled = client.capabilities();
    for contract in CONTRACTS {
        assert!(matches!(
            client.lookup_company("not-an-id", contract.padded_lower).await,
            Err(error @ LookupError { id: eu_company_lookup::ErrorId::OperationDisabled, .. })
                if error.details.operation == Some(Operation::LookupCompany)
                    && error.details.identifier_scheme == Some(contract.scheme)
        ));
        assert!(
            !enabled
                .iter()
                .flat_map(|c| &c.providers)
                .any(|p| p.provider == contract.provider)
        );
    }
}
