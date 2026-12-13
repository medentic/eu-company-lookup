use super::{LvBusinessId, LvCompanyLookupResult, decode};
use crate::http_capture::SendTraced;
use crate::registry_transport::{self, Admission, Spacing, define_registry_config, network};
use crate::{LookupError, Provider, RegistryFailure};
use std::sync::Arc;
use tokio::sync::Mutex;

const ENDPOINT: &str = "https://data.gov.lv/dati/api/3/action/datastore_search";

define_registry_config! {
    /// Latvian public registry transport bounds, independent of VIES and Bulgarian registry limits.
    pub struct LvRegistryConfig {
        interval_doc = "Request start spacing. Default: 2 seconds; minimum: 1 second (library policy)."
    }
}

/// Single-identifier Latvian public registry client with admission shared across clones. No automatic
/// retries, redirects, ambient proxies, cookies or persistent cache.
#[derive(Clone)]
pub struct LvRegistryClient {
    http: reqwest::Client,
    config: LvRegistryConfig,
    admission: Arc<Mutex<Admission>>,
    endpoint: String,
    #[cfg(test)]
    captured: Arc<std::sync::Mutex<serde_json::Value>>,
}
impl std::fmt::Debug for LvRegistryClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LvRegistryClient")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}
impl LvRegistryClient {
    /// Construct a client with bounded defaults.
    pub fn new() -> Result<Self, LookupError> {
        Self::with_config(LvRegistryConfig::default())
    }
    /// Construct with explicit bounds; library policy requires at least one-second spacing.
    pub fn with_config(config: LvRegistryConfig) -> Result<Self, LookupError> {
        let http = config.bounds().client("invalid Latvian registry bounds")?;
        Ok(Self {
            http,
            config,
            admission: Arc::new(Admission::new()),
            endpoint: ENDPOINT.into(),
            #[cfg(test)]
            captured: Arc::new(std::sync::Mutex::new(serde_json::Value::Null)),
        })
    }
    /// Look up the current Latvian public registry observation by full business ID.
    pub async fn lookup(&self, value: &str) -> Result<LvCompanyLookupResult, LookupError> {
        let id = LvBusinessId::parse(value)?;
        registry_transport::execute_company(
            &self.admission,
            &self.config.bounds(),
            Provider::LatvianOpenData,
            Spacing::AfterCompletion,
            self.send(&id),
        )
        .await
    }
    async fn send(&self, id: &LvBusinessId) -> Result<LvCompanyLookupResult, RegistryFailure> {
        let url = registry_transport::ckan::query(
            &self.endpoint,
            decode::RESOURCE,
            "regcode",
            id.as_str(),
        )?;
        let bytes = self.request(url, "base").await?;
        let mut record = decode::decode(&bytes, id)?;
        // A complete closure observation needs no additional proceeding lookups.
        if super::mapping::resolved_status(&record) == Some(crate::CompanyStatus::Closed) {
            return Ok(record);
        }
        let mut bodies = Vec::new();
        for (name, resource, field) in super::lifecycle::SOURCES {
            tokio::time::sleep(self.config.start_interval).await;
            let mut url =
                registry_transport::ckan::query(&self.endpoint, resource, field, id.as_str())?;
            let query: Vec<(String, String)> = url
                .query_pairs()
                .filter(|(k, _)| k != "limit")
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            url.query_pairs_mut()
                .clear()
                .extend_pairs(query)
                .append_pair("limit", "100");
            bodies.push(self.request(url, name).await?);
        }
        record.details.lifecycle = Some(super::lifecycle::decode(
            &bodies[0], &bodies[1], &bodies[2], id,
        )?);
        Ok(record)
    }
    async fn request(&self, url: reqwest::Url, _stage: &str) -> Result<Vec<u8>, RegistryFailure> {
        let response = self
            .http
            .get(url)
            .header("Accept", "application/json")
            .send_traced()
            .await
            .map_err(network)?;
        #[cfg(test)]
        {
            let mut capture = self.captured.lock().unwrap();
            if capture.is_null() {
                *capture = serde_json::json!({});
            }
            let slot = if _stage == "base" {
                &mut *capture
            } else {
                &mut capture["lifecycle"][_stage]
            };
            *slot = registry_transport::capture_meta(&response);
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
            let mut capture = self.captured.lock().unwrap();
            let slot = if _stage == "base" {
                &mut *capture
            } else {
                &mut capture["lifecycle"][_stage]
            };
            slot["body"] = serde_json::json!(String::from_utf8_lossy(&bytes));
        }
        Ok(bytes)
    }
    #[cfg(test)]
    pub(crate) fn for_test(endpoint: String, config: LvRegistryConfig) -> Self {
        let mut client = Self::with_config(config).unwrap();
        client.endpoint = endpoint;
        client
    }
}

#[cfg(test)]
impl LvRegistryClient {
    pub(super) fn begin_capture(&self) {
        *self.captured.lock().unwrap() = serde_json::Value::Null;
    }
    pub(super) fn take_capture(&self) -> serde_json::Value {
        self.captured.lock().unwrap().take()
    }
}
