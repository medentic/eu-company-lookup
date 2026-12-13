use super::{GrBusinessId, GrCompanyLookupResult, decode};
use crate::http_capture::SendTraced;
use crate::registry_transport::{self, Admission, Spacing, define_registry_config, network};
use crate::{LookupError, Provider, RegistryFailure};
use std::sync::Arc;
use tokio::sync::Mutex;

const ENDPOINT: &str = "https://publicity.businessportal.gr/api/company/details";

define_registry_config! {
    /// GEMI public details transport bounds, independent of VIES and Bulgarian registry limits.
    pub struct GrRegistryConfig {
        interval_doc = "Request start spacing. Default: 2 seconds; minimum: 1 second (library policy)."
    }
}

/// Single-GEMI number GEMI public details client with admission shared across clones. No automatic
/// retries, redirects, ambient proxies, cookies or persistent cache.
#[derive(Clone)]
pub struct GrRegistryClient {
    http: reqwest::Client,
    config: GrRegistryConfig,
    admission: Arc<Mutex<Admission>>,
    endpoint: String,
    #[cfg(test)]
    captured: Arc<std::sync::Mutex<serde_json::Value>>,
}
impl std::fmt::Debug for GrRegistryClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GrRegistryClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}
impl GrRegistryClient {
    /// Construct a client with bounded defaults.
    pub fn new() -> Result<Self, LookupError> {
        Self::with_config(GrRegistryConfig::default())
    }
    /// Construct with explicit bounds; library policy requires at least one-second spacing.
    pub fn with_config(config: GrRegistryConfig) -> Result<Self, LookupError> {
        let http = config.bounds().client("invalid Greek registry bounds")?;
        Ok(Self {
            http,
            config,
            admission: Arc::new(Admission::new()),
            endpoint: ENDPOINT.into(),
            #[cfg(test)]
            captured: Arc::new(std::sync::Mutex::new(serde_json::Value::Null)),
        })
    }
    /// Look up the current GEMI public details observation by full GEMI number.
    pub async fn lookup(&self, value: &str) -> Result<GrCompanyLookupResult, LookupError> {
        let id = GrBusinessId::parse(value)?;
        registry_transport::execute_company(
            &self.admission,
            &self.config.bounds(),
            Provider::GreekGemi,
            Spacing::FromStart,
            self.send(&id),
        )
        .await
    }
    async fn send(&self, id: &GrBusinessId) -> Result<GrCompanyLookupResult, RegistryFailure> {
        let response = self
            .http
            .post(&self.endpoint)
            .header("Content-Type", "application/json")
            .body(
                serde_json::json!({"query":{"arGEMI":id.as_str()},"token":null,"language":"el"})
                    .to_string(),
            )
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
    pub(crate) fn for_test(endpoint: String, config: GrRegistryConfig) -> Self {
        let mut client = Self::with_config(config).unwrap();
        client.endpoint = endpoint;
        client
    }
}

#[cfg(test)]
impl GrRegistryClient {
    pub(super) fn begin_capture(&self) {
        *self.captured.lock().unwrap() = serde_json::Value::Null;
    }
    pub(super) fn take_capture(&self) -> serde_json::Value {
        self.captured.lock().unwrap().take()
    }
}
