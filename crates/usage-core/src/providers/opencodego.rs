use super::{finite, reset};
use crate::{
    credentials, http, model, Config, Credential, Environment, HttpTransport, ProviderId,
    ProviderUsage, UsageError, UsageProvider, Window,
};
use serde_json::Value;
use time::OffsetDateTime;

pub struct OpenCodeGo;
impl UsageProvider for OpenCodeGo {
    fn id(&self) -> ProviderId {
        ProviderId::OpenCodeGo
    }
    fn credentials(&self, config: &Config, env: &Environment) -> Result<Credential, UsageError> {
        credentials::opencodego(config, env)
    }
    fn fetch(
        &self,
        config: &Config,
        _env: &Environment,
        credential: &Credential,
        transport: &dyn HttpTransport,
        now: OffsetDateTime,
    ) -> Result<ProviderUsage, UsageError> {
        let endpoint = config
            .opencodego
            .endpoint
            .as_deref()
            .unwrap_or("https://opencode.ai/zen/go/v1/usage");
        let bearer = credential.bearer();
        let response = transport.get(
            endpoint,
            &[
                ("Authorization", bearer.as_str()),
                ("Accept", "application/json"),
            ],
        )?;
        parse(&http::json_response(response, now)?, now)
    }
}

pub fn parse(json: &Value, now: OffsetDateTime) -> Result<ProviderUsage, UsageError> {
    let mut usage = ProviderUsage::new(ProviderId::OpenCodeGo);
    usage.source = "Go usage API".into();
    for (key, id, label, seconds) in [
        ("rolling", "session", "5h", 18_000),
        ("weekly", "weekly", "Weekly", 604_800),
        ("monthly", "monthly", "Monthly", 2_592_000),
    ] {
        let Some(raw) = json.get("usage").and_then(|usage| usage.get(key)) else {
            continue;
        };
        // The Go API reports percentage units: 0.5 means 0.5%, not half the quota.
        let Some(percent) = finite(raw.get("percent")) else {
            usage.partial = true;
            continue;
        };
        let mut window = Window::new(id, label, percent.clamp(0.0, 100.0));
        window.window_seconds = Some(seconds);
        window.resets_at = reset_at(raw, now);
        usage.windows.push(window);
    }
    if !usage.windows.iter().any(|window| window.id == "session") {
        return Err(UsageError::parse("OpenCode Go usage has no 5-hour quota"));
    }
    usage.update_legacy_fields();
    Ok(usage)
}

fn reset_at(window: &Value, now: OffsetDateTime) -> Option<String> {
    if let Some(seconds) = finite(window.get("resetInSec")) {
        return now
            .checked_add(time::Duration::seconds(seconds.max(0.0) as i64))
            .map(model::timestamp);
    }
    let raw = window.get("resetsAt").or_else(|| window.get("resetAt"))?;
    match finite(Some(raw)) {
        // Epoch values arrive in seconds or milliseconds.
        Some(epoch) if epoch > 1e12 => model::unix_timestamp((epoch / 1000.0) as i64),
        Some(epoch) => model::unix_timestamp(epoch as i64),
        None => reset(Some(raw)),
    }
}
