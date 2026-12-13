use crate::{
    BgRegistryClient, BgRegistryConfig, ClientConfig, CompanyLookupResult, IdentifierScheme,
    JurisdictionCapabilities, LookupError, Operation, Provider, RoRegistryClient, RoRegistryConfig,
    VatLookupResult,
};

/// Provider-independent lookup facade. Clones share each enabled adapter's
/// admission state. No automatic retry or cross-provider fallback is introduced.
#[derive(Clone, Debug)]
pub struct Client {
    vies: Option<crate::vies::ViesClient>,
    bg: Option<crate::bg::BgCompanyClient>,
    ro: Option<RoRegistryClient>,
    cz: Option<crate::CzRegistryClient>,
    at: Option<crate::AtRegistryClient>,
    be: Option<crate::BeRegistryClient>,
    fi: Option<crate::FiRegistryClient>,
    fr: Option<crate::FrRegistryClient>,
    is: Option<crate::IsRegistryClient>,
    ie: Option<crate::IeRegistryClient>,
    lt: Option<crate::LtRegistryClient>,
    lv: Option<crate::LvRegistryClient>,
    sk: Option<crate::SkRegistryClient>,
    pl: Option<crate::PlRegistryClient>,
    no: Option<crate::NoRegistryClient>,
    ee: Option<crate::EeRegistryClient>,
    gr: Option<crate::GrRegistryClient>,
}

/// Named adapter configuration. Defaults enable all implemented lookup adapters;
/// use `empty()` to explicitly select only the adapters your application needs.
#[derive(Clone, Debug)]
pub struct ClientBuilder {
    vies: Option<ClientConfig>,
    bg: Option<BgRegistryConfig>,
    ro: Option<RoRegistryConfig>,
    cz: Option<crate::CzRegistryConfig>,
    at: Option<crate::AtRegistryConfig>,
    be: Option<crate::BeRegistryConfig>,
    fi: Option<crate::FiRegistryConfig>,
    fr: Option<crate::FrRegistryConfig>,
    is: Option<crate::IsRegistryConfig>,
    ie: Option<crate::IeRegistryConfig>,
    lt: Option<crate::LtRegistryConfig>,
    lv: Option<crate::LvRegistryConfig>,
    sk: Option<crate::SkRegistryConfig>,
    pl: Option<crate::PlRegistryConfig>,
    no: Option<crate::NoRegistryConfig>,
    ee: Option<crate::EeRegistryConfig>,
    gr: Option<crate::GrRegistryConfig>,
}
impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            vies: Some(Default::default()),
            bg: Some(Default::default()),
            ro: Some(Default::default()),
            cz: Some(Default::default()),
            at: Some(Default::default()),
            be: Some(Default::default()),
            fi: Some(Default::default()),
            fr: Some(Default::default()),
            is: Some(Default::default()),
            ie: Some(Default::default()),
            lt: Some(Default::default()),
            lv: Some(Default::default()),
            sk: Some(Default::default()),
            pl: Some(Default::default()),
            no: Some(Default::default()),
            ee: Some(Default::default()),
            gr: Some(Default::default()),
        }
    }
}

macro_rules! registry_builder_methods {
    ($(
        $field:ident : $config:ty => ($enable:ident, $enable_doc:literal, $disable:ident, $disable_doc:literal)
    ),* $(,)?) => {
        $(
            #[doc = $enable_doc]
            pub fn $enable(mut self, config: $config) -> Self {
                self.$field = Some(config);
                self
            }
            #[doc = $disable_doc]
            pub fn $disable(mut self) -> Self {
                self.$field = None;
                self
            }
        )*
    };
}

impl ClientBuilder {
    /// Start with no adapters enabled. Building this configuration creates no HTTP clients.
    pub fn empty() -> Self {
        Self {
            vies: None,
            bg: None,
            ro: None,
            cz: None,
            at: None,
            be: None,
            fi: None,
            fr: None,
            is: None,
            ie: None,
            lt: None,
            lv: None,
            sk: None,
            pl: None,
            no: None,
            ee: None,
            gr: None,
        }
    }
    /// Enable standalone VIES with these transport/admission bounds.
    /// BG company verification shares this client and its admission limits.
    pub fn vies(mut self, config: ClientConfig) -> Self {
        self.vies = Some(config);
        self
    }
    /// Disable only standalone VAT lookup operations.
    /// BG company lookup still performs its required internal VIES check, using defaults.
    pub fn without_vies(mut self) -> Self {
        self.vies = None;
        self
    }
    registry_builder_methods! {
        bg: BgRegistryConfig => (
            bulgarian_registry, "Enable Bulgarian register lookup, retaining Commercial Register/BULSTAT fallback.",
            without_bulgarian_registry, "Disable the Bulgarian register lookup, including its BULSTAT fallback."
        ),
        ro: RoRegistryConfig => (
            romanian_registry, "Enable Romanian ANAF lookup with independent bounds.",
            without_romanian_registry, "Disable Romanian ANAF lookup."
        ),
        gr: crate::GrRegistryConfig => (
            greek_registry, "Enable anonymous Greek GEMI company lookup.",
            without_greek_registry, "Disable Greek GEMI company lookup."
        ),
        be: crate::BeRegistryConfig => (
            belgian_registry, "Enable anonymous Belgian NBB Consult lookup.",
            without_belgian_registry, "Disable Belgian NBB Consult lookup."
        ),
        fi: crate::FiRegistryConfig => (
            finnish_registry, "Enable anonymous Finnish PRH YTJ lookup.",
            without_finnish_registry, "Disable Finnish PRH YTJ lookup."
        ),
        fr: crate::FrRegistryConfig => (
            french_registry, "Enable anonymous French API Recherche Entreprises lookup.",
            without_french_registry, "Disable French API Recherche Entreprises lookup."
        ),
        is: crate::IsRegistryConfig => (
            icelandic_registry, "Enable anonymous Icelandic public company-register lookup.",
            without_icelandic_registry, "Disable Icelandic public company-register lookup."
        ),
        ie: crate::IeRegistryConfig => (
            irish_registry, "Enable anonymous Irish CRO open-data lookup.",
            without_irish_registry, "Disable Irish CRO open-data lookup."
        ),
        lt: crate::LtRegistryConfig => (
            lithuanian_registry, "Enable anonymous Lithuanian legal-entity open-data lookup.",
            without_lithuanian_registry, "Disable Lithuanian legal-entity open-data lookup."
        ),
        lv: crate::LvRegistryConfig => (
            latvian_registry, "Enable anonymous Latvian registry open-data lookup.",
            without_latvian_registry, "Disable Latvian registry open-data lookup."
        ),
        sk: crate::SkRegistryConfig => (
            slovak_registry, "Enable anonymous Slovak RÚZ accounting-entity lookup.",
            without_slovak_registry, "Disable Slovak RÚZ accounting-entity lookup."
        ),
        pl: crate::PlRegistryConfig => (
            polish_registry, "Enable anonymous Polish KRS lookup.",
            without_polish_registry, "Disable Polish KRS lookup."
        ),
        no: crate::NoRegistryConfig => (
            norwegian_registry, "Enable anonymous Norwegian Enhetsregisteret lookup.",
            without_norwegian_registry, "Disable Norwegian Enhetsregisteret lookup."
        ),
        ee: crate::EeRegistryConfig => (
            estonian_registry, "Enable anonymous Estonian RIK public registry lookup.",
            without_estonian_registry, "Disable Estonian RIK public registry lookup."
        ),
        at: crate::AtRegistryConfig => (
            austrian_registry, "Enable anonymous Austrian Firmenbuch lookup.",
            without_austrian_registry, "Disable Austrian Firmenbuch lookup."
        ),
        cz: crate::CzRegistryConfig => (
            czech_registry, "Enable Czech ARES lookup.",
            without_czech_registry, "Disable Czech ARES lookup."
        ),
    }
    /// Validate and construct only the enabled adapters. Makes no provider requests.
    pub fn build(self) -> Result<Client, LookupError> {
        let vies = self
            .vies
            .map(crate::vies::ViesClient::with_config)
            .transpose()?;
        let bg = self
            .bg
            .map(|config| -> Result<_, LookupError> {
                let verification = match &vies {
                    Some(client) => client.clone(),
                    None => crate::vies::ViesClient::with_config(Default::default())?,
                };
                Ok(crate::bg::BgCompanyClient::new(
                    BgRegistryClient::with_config(config)?,
                    verification,
                ))
            })
            .transpose()?;
        Ok(Client {
            is: self
                .is
                .map(crate::IsRegistryClient::with_config)
                .transpose()?,
            ie: self
                .ie
                .map(crate::IeRegistryClient::with_config)
                .transpose()?,
            lt: self
                .lt
                .map(crate::LtRegistryClient::with_config)
                .transpose()?,
            lv: self
                .lv
                .map(crate::LvRegistryClient::with_config)
                .transpose()?,
            sk: self
                .sk
                .map(crate::SkRegistryClient::with_config)
                .transpose()?,
            pl: self
                .pl
                .map(crate::PlRegistryClient::with_config)
                .transpose()?,
            no: self
                .no
                .map(crate::NoRegistryClient::with_config)
                .transpose()?,
            ee: self
                .ee
                .map(crate::EeRegistryClient::with_config)
                .transpose()?,
            fr: self
                .fr
                .map(crate::FrRegistryClient::with_config)
                .transpose()?,
            fi: self
                .fi
                .map(crate::FiRegistryClient::with_config)
                .transpose()?,
            gr: self
                .gr
                .map(crate::GrRegistryClient::with_config)
                .transpose()?,
            be: self
                .be
                .map(crate::BeRegistryClient::with_config)
                .transpose()?,
            at: self
                .at
                .map(crate::AtRegistryClient::with_config)
                .transpose()?,
            vies,
            bg,
            ro: self.ro.map(RoRegistryClient::with_config).transpose()?,
            cz: self
                .cz
                .map(crate::CzRegistryClient::with_config)
                .transpose()?,
        })
    }
}

fn disabled(operation: Operation, identifier_scheme: IdentifierScheme) -> LookupError {
    LookupError::from(crate::model::LookupFailure::OperationDisabled {
        operation,
        identifier_scheme,
    })
}

impl Client {
    /// ISO 3166-1 alpha-2 countries supported by company lookup.
    ///
    /// This lists compiled support; use `capabilities()` to inspect which
    /// providers are enabled on a particular client.
    pub const SUPPORTED_COMPANY_COUNTRIES: [&'static str; 16] = [
        "AT", "BE", "BG", "CZ", "EE", "GR", "FI", "FR", "IE", "LT", "LV", "PL", "RO", "SK", "IS",
        "NO",
    ];

    /// Configure adapters by name, starting with all current adapters enabled.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }
    /// Enable all implemented adapters with bounded defaults.
    pub fn new() -> Result<Self, LookupError> {
        Self::builder().build()
    }
    /// Customize VIES; registry adapters retain defaults.
    pub fn with_config(config: ClientConfig) -> Result<Self, LookupError> {
        Self::builder().vies(config).build()
    }
    /// Compatibility convenience for configuring VIES and Bulgaria.
    pub fn with_configs(config: ClientConfig, bg: BgRegistryConfig) -> Result<Self, LookupError> {
        Self::builder().vies(config).bulgarian_registry(bg).build()
    }
    /// Compatibility convenience; prefer named builder methods for new integrations.
    pub fn with_registry_configs(
        config: ClientConfig,
        bg: BgRegistryConfig,
        ro: RoRegistryConfig,
    ) -> Result<Self, LookupError> {
        Self::builder()
            .vies(config)
            .bulgarian_registry(bg)
            .romanian_registry(ro)
            .build()
    }
    /// Capabilities of adapters enabled on this client. Empty provider lists do
    /// not establish lookup support. This describes public operations, not internal
    /// dependencies: BG company lookup always uses VIES for eligible identifiers.
    /// Use the free `capabilities()` for compiled support.
    pub fn capabilities(&self) -> Vec<JurisdictionCapabilities> {
        let mut catalog = crate::capabilities();
        for country in &mut catalog {
            country.providers.retain(|p| match p.provider {
                Provider::Vies => self.vies.is_some(),
                Provider::BulgarianCommercialRegister | Provider::Bulstat => self.bg.is_some(),
                Provider::RomanianAnaf => self.ro.is_some(),
                Provider::CzechAres => self.cz.is_some(),
                Provider::AustrianFirmenbuch => self.at.is_some(),
                Provider::BelgianNbb => self.be.is_some(),
                Provider::FinnishPrh => self.fi.is_some(),
                Provider::FrenchRechercheEntreprises => self.fr.is_some(),
                Provider::IcelandicSkatturinn => self.is.is_some(),
                Provider::IrishCro => self.ie.is_some(),
                Provider::LithuanianJar => self.lt.is_some(),
                Provider::LatvianOpenData => self.lv.is_some(),
                Provider::SlovakRuz => self.sk.is_some(),
                Provider::PolishKrs => self.pl.is_some(),
                Provider::NorwegianBrreg => self.no.is_some(),
                Provider::EstonianRik => self.ee.is_some(),
                Provider::GreekGemi => self.gr.is_some(),
            });
        }
        catalog
    }
    /// VIES lookup; an explicitly disabled adapter returns a local typed error.
    pub async fn lookup_vat(&self, value: &str) -> Result<VatLookupResult, LookupError> {
        self.vies
            .as_ref()
            .ok_or_else(|| disabled(Operation::LookupVat, IdentifierScheme::Vat))?
            .lookup_vat(value)
            .await
    }
    /// Print a matched VIES result with its consultation number as a locked A4 PDF.
    /// Pass a requester VAT ID explicitly, or pass `None` to use
    /// [`ClientConfig::requester_vat`]. The returned bytes open without a password.
    #[cfg(feature = "vies-pdf")]
    pub async fn vies_result_pdf<'a>(
        &self,
        checked_vat: &str,
        requester_vat: impl Into<Option<&'a str>>,
    ) -> Result<Vec<u8>, LookupError> {
        self.vies
            .as_ref()
            .ok_or_else(|| disabled(Operation::ViesResultPdf, IdentifierScheme::Vat))?
            .result_pdf(checked_vat, requester_vat.into())
            .await
    }
    #[cfg(all(test, feature = "vies-pdf"))]
    pub(crate) fn set_pdf_test_url(&mut self, url: String) {
        self.vies.as_mut().unwrap().pdf_test_url = Some(url);
    }
    /// Boolean convenience over the same VIES observation; failures never become false.
    pub async fn is_vat_valid(&self, value: &str) -> Result<bool, LookupError> {
        let vies = self
            .vies
            .as_ref()
            .ok_or_else(|| disabled(Operation::IsVatValid, IdentifierScheme::Vat))?;
        Ok(vies.lookup_vat(value).await?.valid)
    }
    /// Look up a national business identifier using its ISO 3166-1 alpha-2 country.
    ///
    /// Supports countries in [Self::SUPPORTED_COMPANY_COUNTRIES]
    /// (case-insensitive, surrounding whitespace ignored).
    /// Supply the national code without a VAT prefix. Leading zeroes are preserved.
    /// Returns a common company view with typed source details. Romanian lookups
    /// request today's fiscal status in Europe/Bucharest. BG nine-digit results are
    /// automatically checked by the BG adapter through VIES; errors propagate, adding its own
    /// deadline after the registry lookup. A valid, name-matched response fills VAT
    /// fields. Negative or unnamed/mismatched responses retain unknown VAT fields
    /// and remain available in `registryDetails.data.vatVerification`.
    /// Thirteen-digit branch IDs are not converted to VAT candidates.
    ///
    /// Unsupported countries return `UnsupportedIdentifierScheme`. For supported
    /// countries, disabled adapters return `OperationDisabled` before ID validation.
    pub async fn lookup_company(
        &self,
        value: &str,
        country: &str,
    ) -> Result<CompanyLookupResult, LookupError> {
        let country = country.trim().to_ascii_uppercase();
        if !Self::SUPPORTED_COMPANY_COUNTRIES.contains(&country.as_str()) {
            return Err(LookupError::from(
                crate::model::LookupFailure::UnsupportedIdentifierScheme,
            ));
        }
        macro_rules! dispatch {
            ($($code:literal => ($field:ident, $scheme:ident)),* $(,)?) => {
                match country.as_str() {
                    "BG" => {
                        company_adapter(&self.bg, IdentifierScheme::BgBusinessId)?
                            .lookup(value)
                            .await
                    }
                    $(
                        $code => company_adapter(&self.$field, IdentifierScheme::$scheme)?
                            .lookup(value)
                            .await
                            .map(Into::into),
                    )*
                    _ => Err(LookupError::from(
                        crate::model::LookupFailure::UnsupportedIdentifierScheme,
                    )),
                }
            };
        }
        dispatch! {
            "RO" => (ro, RoBusinessId),
            "AT" => (at, AtBusinessId),
            "BE" => (be, BeBusinessId),
            "FI" => (fi, FiBusinessId),
            "FR" => (fr, FrBusinessId),
            "IS" => (is, IsBusinessId),
            "IE" => (ie, IeBusinessId),
            "LT" => (lt, LtBusinessId),
            "LV" => (lv, LvBusinessId),
            "SK" => (sk, SkBusinessId),
            "PL" => (pl, PlBusinessId),
            "NO" => (no, NoBusinessId),
            "EE" => (ee, EeBusinessId),
            "GR" => (gr, GrBusinessId),
            "CZ" => (cz, CzBusinessId),
        }
    }
}

fn company_adapter<T>(adapter: &Option<T>, scheme: IdentifierScheme) -> Result<&T, LookupError> {
    adapter
        .as_ref()
        .ok_or_else(|| disabled(Operation::LookupCompany, scheme))
}

#[cfg(test)]
impl Client {
    pub(crate) fn with_test_registries(bg: BgRegistryClient, ro: RoRegistryClient) -> Self {
        Self {
            bg: Some(crate::bg::BgCompanyClient::new(
                bg,
                crate::vies::ViesClient::for_test(
                    "http://127.0.0.1:1/unused".into(),
                    Default::default(),
                ),
            )),
            ro: Some(ro),
            ..Self::empty_for_test()
        }
    }
    pub(crate) fn with_test_vies(mut self, endpoint: String) -> Self {
        self.bg
            .as_mut()
            .unwrap()
            .set_test_vies(crate::vies::ViesClient::for_test(
                endpoint,
                Default::default(),
            ));
        self
    }
    pub(crate) fn for_test(endpoint: String, config: ClientConfig) -> Self {
        let mut client = Self::new().unwrap();
        client.vies = Some(crate::vies::ViesClient::for_test(endpoint, config));
        client
    }
}

#[cfg(test)]
macro_rules! test_registry_constructors {
    ($($name:ident => ($field:ident : $ty:ty)),* $(,)?) => {
        $(
            pub(crate) fn $name($field: $ty) -> Self {
                Self {
                    $field: Some($field),
                    ..Self::empty_for_test()
                }
            }
        )*
    };
}

#[cfg(test)]
impl Client {
    test_registry_constructors! {
        with_test_czech => (cz: crate::CzRegistryClient),
        with_test_austrian => (at: crate::AtRegistryClient),
        with_test_belgian => (be: crate::BeRegistryClient),
        with_test_finnish => (fi: crate::FiRegistryClient),
        with_test_french => (fr: crate::FrRegistryClient),
        with_test_icelandic => (is: crate::IsRegistryClient),
        with_test_irish => (ie: crate::IeRegistryClient),
        with_test_lithuanian => (lt: crate::LtRegistryClient),
        with_test_latvian => (lv: crate::LvRegistryClient),
        with_test_slovak => (sk: crate::SkRegistryClient),
        with_test_polish => (pl: crate::PlRegistryClient),
        with_test_norwegian => (no: crate::NoRegistryClient),
        with_test_estonian => (ee: crate::EeRegistryClient),
        with_test_greek => (gr: crate::GrRegistryClient),
    }

    fn empty_for_test() -> Self {
        // The empty builder constructs no transports, including the BG VIES dependency.
        ClientBuilder::empty().build().unwrap()
    }
}
