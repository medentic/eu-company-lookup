use super::{LtBusinessId, LtCompanyLookupResult, decode};
use crate::http_capture::SendTraced;
use crate::registry_transport::{self, Admission, Spacing, define_registry_config, network};
use crate::{LookupError, Provider, RegistryFailure};
use std::sync::Arc;
use tokio::sync::Mutex;

const ENDPOINT: &str = "https://get.data.gov.lt/datasets/gov/rc/jar/iregistruoti/JuridinisAsmuo";

define_registry_config! {
    /// Lithuanian public registry transport bounds, independent of VIES and Bulgarian registry limits.
    pub struct LtRegistryConfig {
        interval_doc = "Request start spacing. Default: 2 seconds; minimum: 1 second (library policy)."
    }
}

/// Single-identifier Lithuanian public registry client with admission shared across clones. No automatic
/// retries, redirects, ambient proxies, cookies or persistent cache.
#[derive(Clone)]
pub struct LtRegistryClient {
    http: reqwest::Client,
    config: LtRegistryConfig,
    admission: Arc<Mutex<Admission>>,
    endpoint: String,
    #[cfg(test)]
    captured: Arc<std::sync::Mutex<serde_json::Value>>,
}
impl std::fmt::Debug for LtRegistryClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LtRegistryClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}
impl LtRegistryClient {
    /// Construct a client with bounded defaults.
    pub fn new() -> Result<Self, LookupError> {
        Self::with_config(LtRegistryConfig::default())
    }
    /// Construct with explicit bounds; library policy requires at least one-second spacing.
    pub fn with_config(config: LtRegistryConfig) -> Result<Self, LookupError> {
        let http = config
            .bounds()
            .client("invalid Lithuanian registry bounds")?;
        Ok(Self {
            http,
            config,
            admission: Arc::new(Admission::new()),
            endpoint: ENDPOINT.into(),
            #[cfg(test)]
            captured: Arc::new(std::sync::Mutex::new(serde_json::Value::Null)),
        })
    }
    /// Look up the current Lithuanian public registry observation by full business ID.
    pub async fn lookup(&self, value: &str) -> Result<LtCompanyLookupResult, LookupError> {
        let id = LtBusinessId::parse(value)?;
        registry_transport::execute_company(
            &self.admission,
            &self.config.bounds(),
            Provider::LithuanianJar,
            Spacing::FromStart,
            self.send(&id),
        )
        .await
    }
    async fn send(&self, id: &LtBusinessId) -> Result<LtCompanyLookupResult, RegistryFailure> {
        let response = self
            .http
            .get(format!(
                "{}?ja_kodas={}&limit(2)",
                self.endpoint,
                id.as_str()
            ))
            .header("Accept", "application/json")
            .send_traced()
            .await
            .map_err(network)?;
        #[cfg(test)]
        {
            *self.captured.lock().unwrap() = registry_transport::capture_meta(&response);
        }
        let status = response.status().as_u16();
        registry_transport::check_status(
            status,
            registry_transport::retry_after(&response),
            &[200],
        )?;
        let bytes = registry_transport::json_body(response, self.config.max_response_bytes).await?;
        #[cfg(test)]
        {
            self.captured.lock().unwrap()["body"] =
                serde_json::json!(String::from_utf8_lossy(&bytes));
        }
        decode::decode(&bytes, id)
    }
    #[cfg(test)]
    pub(crate) fn for_test(endpoint: String, config: LtRegistryConfig) -> Self {
        let mut client = Self::with_config(config).unwrap();
        client.endpoint = endpoint;
        client
    }
}

#[cfg(test)]
impl LtRegistryClient {
    pub(super) fn begin_capture(&self) {
        *self.captured.lock().unwrap() = serde_json::Value::Null;
    }
    pub(super) fn take_capture(&self) -> serde_json::Value {
        self.captured.lock().unwrap().take()
    }
}
