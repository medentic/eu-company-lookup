//! Private mechanics for bounded anonymous registry requests.
//! Identity, accepted HTTP statuses and source decoding remain adapter-owned.
use crate::{LookupError, Provider, RegistryFailure, RetryAfter, UnavailabilityReason};
use std::{future::Future, time::Duration};
use tokio::{sync::Mutex, time::Instant};

pub(crate) struct Bounds {
    pub timeout: Duration,
    pub connect_timeout: Duration,
    pub start_interval: Duration,
    pub failure_cooldown: Duration,
    pub max_response_bytes: usize,
    /// Capture raw HTTP requests/responses in errors. Default: false; may expose sensitive data.
    pub raw_debug: bool,
}
impl Bounds {
    pub(crate) fn client(&self, message: &'static str) -> Result<reqwest::Client, LookupError> {
        if self.timeout.is_zero()
            || self.timeout > Duration::from_secs(300)
            || self.connect_timeout.is_zero()
            || self.connect_timeout > self.timeout
            || self.start_interval < Duration::from_secs(1)
            || self.start_interval > Duration::from_secs(86400)
            || self.failure_cooldown.is_zero()
            || self.failure_cooldown > Duration::from_secs(86400)
            || !(1..=4_194_304).contains(&self.max_response_bytes)
        {
            return Err(LookupError::from(
                crate::model::LookupFailure::InvalidConfiguration(message),
            ));
        }
        http_client(self.connect_timeout, Some(self.timeout))
            .map_err(|_| LookupError::from(crate::model::LookupFailure::ClientInitialization))
    }
}

pub(crate) fn http_client(
    connect_timeout: Duration,
    timeout: Option<Duration>,
) -> Result<reqwest::Client, reqwest::Error> {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .connect_timeout(connect_timeout)
        .user_agent(concat!("eu-company-lookup/", env!("CARGO_PKG_VERSION")));
    if let Some(timeout) = timeout {
        builder = builder.timeout(timeout);
    }
    builder.build()
}

pub(crate) fn cooldown_remaining_seconds(cooldown: Option<Instant>) -> Option<u64> {
    let now = Instant::now();
    let end = cooldown.filter(|end| *end > now)?;
    let left = end.saturating_duration_since(now);
    Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
}

pub(crate) fn parse_retry_after(value: &str) -> Option<RetryAfter> {
    let value = value.trim();
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) {
        return value.parse().ok().map(RetryAfter::Seconds);
    }
    httpdate::parse_http_date(value)
        .ok()
        .and_then(|d| jiff::Timestamp::try_from(d).ok())
        .map(RetryAfter::Date)
}

pub(crate) fn retry_delay(value: &RetryAfter) -> Duration {
    match value {
        RetryAfter::Seconds(seconds) => Duration::from_secs(*seconds),
        RetryAfter::Date(date) => (date.duration_since(jiff::Timestamp::now()))
            .try_into()
            .unwrap_or_default(),
    }
}
pub(crate) struct Admission {
    next: Instant,
    cooldown: Option<Instant>,
}
impl Admission {
    pub(crate) fn new() -> Mutex<Self> {
        Mutex::new(Self {
            next: Instant::now(),
            cooldown: None,
        })
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Spacing {
    FromStart,
    // Multi-request adapters retain the gap after their final response.
    AfterCompletion,
}
// Dropping an admitted future must retain its completion gap, even if the
// caller cancels during a later HTTP exchange. The admission lock is still held.
struct CompletionSpacing<'a> {
    state: &'a mut Admission,
    interval: Option<Duration>,
}
impl Drop for CompletionSpacing<'_> {
    fn drop(&mut self) {
        if let Some(interval) = self.interval {
            self.state.next = Instant::now() + interval;
        }
    }
}

#[cfg(test)]
pub(crate) async fn execute<T>(
    admission: &Mutex<Admission>,
    bounds: &Bounds,
    provider: Provider,
    spacing: Spacing,
    request: impl Future<Output = Result<T, RegistryFailure>>,
) -> Result<T, LookupError> {
    crate::http_capture::scope(
        bounds.raw_debug,
        bounds.max_response_bytes,
        bounds.timeout,
        provider,
        execute_in_scope(admission, bounds, provider, spacing, request),
    )
    .await
}

// Apply company success policy inside diagnostics, after admission completes.
// Unresolved data does not trigger a provider outage cooldown.
pub(crate) async fn execute_company<T>(
    admission: &Mutex<Admission>,
    bounds: &Bounds,
    provider: Provider,
    spacing: Spacing,
    request: impl Future<Output = Result<T, RegistryFailure>>,
) -> Result<T, LookupError>
where
    T: Clone + Into<crate::CompanyLookupResult>,
{
    crate::http_capture::scope(
        bounds.raw_debug,
        bounds.max_response_bytes,
        bounds.timeout,
        provider,
        async {
            execute_in_scope(admission, bounds, provider, spacing, request)
                .await
                .and_then(crate::model::company_validation::ensure_resolved)
        },
    )
    .await
}

// ANAF also captures validation and definitive misses in its outer request scope.
// Keep admission reusable without nesting or replacing that diagnostic context.
pub(crate) async fn execute_in_scope<T>(
    admission: &Mutex<Admission>,
    bounds: &Bounds,
    provider: Provider,
    spacing: Spacing,
    request: impl Future<Output = Result<T, RegistryFailure>>,
) -> Result<T, LookupError> {
    let deadline = Instant::now() + bounds.timeout;
    let mut state = admission
        .try_lock()
        .map_err(|_| LookupError::from(crate::model::LookupFailure::Busy))?;
    if let Some(retry_after_seconds) = cooldown_remaining_seconds(state.cooldown) {
        return Err(wrap(
            provider,
            RegistryFailure::CoolingDown {
                retry_after_seconds,
            },
        ));
    }
    if state.next >= deadline {
        return Err(LookupError::from(crate::model::LookupFailure::Busy));
    }
    tokio::time::sleep_until(state.next).await;
    if Instant::now() >= deadline {
        return Err(LookupError::from(crate::model::LookupFailure::Busy));
    }
    state.next = Instant::now() + bounds.start_interval;
    // Arm only after admission: cancelling while waiting must not postpone others.
    let completion = CompletionSpacing {
        state: &mut state,
        interval: (spacing == Spacing::AfterCompletion).then_some(bounds.start_interval),
    };
    let result = tokio::time::timeout_at(deadline, request)
        .await
        .unwrap_or_else(|_| Err(unavailable(UnavailabilityReason::Timeout, None)));
    if let Err(
        RegistryFailure::ServiceUnavailable { retry_after, .. }
        | RegistryFailure::RateLimited { retry_after },
    ) = &result
    {
        let delay = retry_after
            .as_ref()
            .map(retry_delay)
            .unwrap_or_default()
            .max(bounds.failure_cooldown)
            .min(Duration::from_secs(315_360_000));
        completion.state.cooldown = Some(Instant::now() + delay);
    }
    drop(completion);
    result.map_err(|error| wrap(provider, error))
}

fn wrap(provider: Provider, error: RegistryFailure) -> LookupError {
    LookupError::from(crate::model::LookupFailure::Registry { provider, error })
}
// Accepted statuses are explicit at the call site. In particular, accepting an
// ARES 404 body does not turn any other registry's 404 into a definitive miss.
pub(crate) fn check_status(
    status: u16,
    retry_after: Option<RetryAfter>,
    accepted: &[u16],
) -> Result<(), RegistryFailure> {
    match status {
        429 => Err(RegistryFailure::RateLimited { retry_after }),
        408 | 504 => Err(unavailable(UnavailabilityReason::Timeout, retry_after)),
        500..=599 => Err(unavailable(UnavailabilityReason::ServerError, retry_after)),
        401 | 403 => Err(RegistryFailure::AccessDenied),
        status if accepted.contains(&status) => Ok(()),
        status => Err(RegistryFailure::Http { status }),
    }
}

pub(crate) mod ckan;

pub(crate) fn retry_after(response: &crate::http_capture::Response) -> Option<RetryAfter> {
    response
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_retry_after)
}
pub(crate) async fn json_body(
    response: crate::http_capture::Response,
    limit: usize,
) -> Result<Vec<u8>, RegistryFailure> {
    body_for_type(response, limit, "application/json").await
}

// Pin the provider's media type (including HTML and versioned JSON) without
// relaxing another provider's response contract.
pub(crate) async fn body_for_type(
    mut response: crate::http_capture::Response,
    limit: usize,
    expected_type: &'static str,
) -> Result<Vec<u8>, RegistryFailure> {
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::trim);
    if !content_type.is_some_and(|v| v.eq_ignore_ascii_case(expected_type)) {
        return Err(RegistryFailure::UnexpectedResponse);
    }
    if response.content_length().is_some_and(|n| n > limit as u64) {
        return Err(RegistryFailure::ResponseTooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err(RegistryFailure::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
pub(crate) fn unavailable(
    reason: UnavailabilityReason,
    retry_after: Option<RetryAfter>,
) -> RegistryFailure {
    RegistryFailure::ServiceUnavailable {
        reason,
        retry_after,
    }
}
pub(crate) fn network(error: reqwest::Error) -> RegistryFailure {
    unavailable(
        if error.is_timeout() {
            UnavailabilityReason::Timeout
        } else {
            UnavailabilityReason::Connection
        },
        None,
    )
}

#[cfg(test)]
pub(crate) fn capture_meta(response: &crate::http_capture::Response) -> serde_json::Value {
    serde_json::json!({
        "httpStatus": response.status().as_u16(),
        "contentType": response.headers().get("content-type").and_then(|v| v.to_str().ok()),
        "retryAfter": response.headers().get("retry-after").and_then(|v| v.to_str().ok()),
    })
}

macro_rules! define_registry_config {
    (
        $(#[$meta:meta])*
        pub struct $name:ident {
            interval_doc = $interval_doc:literal
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        #[non_exhaustive]
        pub struct $name {
            /// Total deadline including admission waiting. Default: 30 seconds.
            pub timeout: std::time::Duration,
            /// Connection timeout. Default: 3 seconds.
            pub connect_timeout: std::time::Duration,
            #[doc = $interval_doc]
            pub start_interval: std::time::Duration,
            /// Cooldown on availability failures or throttling. Default: 60 seconds.
            pub failure_cooldown: std::time::Duration,
            /// Maximum response size. Default: 1 MiB; maximum: 4 MiB.
            pub max_response_bytes: usize,
            /// Capture raw HTTP requests/responses in errors. Default: false; may expose sensitive data.
            pub raw_debug: bool,
        }
        impl Default for $name {
            fn default() -> Self {
                Self {
                    timeout: std::time::Duration::from_secs(30),
                    connect_timeout: std::time::Duration::from_secs(3),
                    start_interval: std::time::Duration::from_secs(2),
                    failure_cooldown: std::time::Duration::from_secs(60),
                    max_response_bytes: 1_048_576,
                    raw_debug: false,
                }
            }
        }
        impl $name {
            fn bounds(&self) -> crate::registry_transport::Bounds {
                crate::registry_transport::Bounds {
                    timeout: self.timeout,
                    connect_timeout: self.connect_timeout,
                    start_interval: self.start_interval,
                    failure_cooldown: self.failure_cooldown,
                    max_response_bytes: self.max_response_bytes,
                    raw_debug: self.raw_debug,
                }
            }
        }
    };
}
pub(crate) use define_registry_config;

#[cfg(test)]
mod tests;
