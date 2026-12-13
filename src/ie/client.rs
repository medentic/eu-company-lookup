use super::{IeBusinessId, IeCompanyLookupResult, decode};
use crate::http_capture::SendTraced;
use crate::registry_transport::{self, Admission, Spacing, define_registry_config, network};
use crate::{LookupError, Provider, RegistryFailure};
use std::sync::Arc;
use tokio::sync::Mutex;

const ENDPOINT: &str = "https://opendata.cro.ie/api/3/action/datastore_search";

define_registry_config! {
    /// Irish public registry transport bounds, independent of VIES and Bulgarian registry limits.
    pub struct IeRegistryConfig {
        interval_doc = "Request start spacing. Default: 2 seconds; minimum: 1 second (library policy)."
    }
}

/// Single-identifier Irish public registry client with admission shared across clones. No automatic
/// retries, redirects, ambient proxies, cookies or persistent cache.
#[derive(Clone)]
pub struct IeRegistryClient {
    http: reqwest::Client,
    config: IeRegistryConfig,
    admission: Arc<Mutex<Admission>>,
    endpoint: String,
    #[cfg(test)]
    captured: Arc<std::sync::Mutex<serde_json::Value>>,
}
impl std::fmt::Debug for IeRegistryClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IeRegistryClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}
impl IeRegistryClient {
    /// Construct a client with bounded defaults.
    pub fn new() -> Result<Self, LookupError> {
        Self::with_config(IeRegistryConfig::default())
    }
    /// Construct with explicit bounds; library policy requires at least one-second spacing.
    pub fn with_config(config: IeRegistryConfig) -> Result<Self, LookupError> {
        let http = config.bounds().client("invalid Irish registry bounds")?;
        Ok(Self {
            http,
            config,
            admission: Arc::new(Admission::new()),
            endpoint: ENDPOINT.into(),
            #[cfg(test)]
            captured: Arc::new(std::sync::Mutex::new(serde_json::Value::Null)),
        })
    }
    /// Look up the current Irish public registry observation by full business ID.
    pub async fn lookup(&self, value: &str) -> Result<IeCompanyLookupResult, LookupError> {
        let id = IeBusinessId::parse(value)?;
        registry_transport::execute_company(
            &self.admission,
            &self.config.bounds(),
            Provider::IrishCro,
            Spacing::FromStart,
            self.send(&id),
        )
        .await
    }
    async fn send(&self, id: &IeBusinessId) -> Result<IeCompanyLookupResult, RegistryFailure> {
        let url = registry_transport::ckan::query(
            &self.endpoint,
            decode::RESOURCE,
            "company_num",
            id.as_str(),
        )?;
        let response = self
            .http
            .get(url)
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
    pub(crate) fn for_test(endpoint: String, config: IeRegistryConfig) -> Self {
        let mut client = Self::with_config(config).unwrap();
        client.endpoint = endpoint;
        client
    }
}

#[cfg(test)]
impl IeRegistryClient {
    pub(super) fn begin_capture(&self) {
        *self.captured.lock().unwrap() = serde_json::Value::Null;
    }
    pub(super) fn take_capture(&self) -> serde_json::Value {
        self.captured.lock().unwrap().take()
    }
}
