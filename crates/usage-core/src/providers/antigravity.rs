use super::{finite, reset, text};
use crate::{
    credentials, Config, Credential, Environment, ErrorKind, HttpTransport, ProviderId,
    ProviderUsage, UsageError, UsageProvider, Window,
};
use serde_json::Value;
use std::{path::Path, time::Duration};
use time::OffsetDateTime;

pub struct Antigravity;
impl UsageProvider for Antigravity {
    fn id(&self) -> ProviderId {
        ProviderId::Antigravity
    }
    fn credentials(&self, _config: &Config, env: &Environment) -> Result<Credential, UsageError> {
        credentials::antigravity(env)
    }
    fn fetch(
        &self,
        config: &Config,
        env: &Environment,
        credential: &Credential,
        _transport: &dyn HttpTransport,
        _now: OffsetDateTime,
    ) -> Result<ProviderUsage, UsageError> {
        let run = env.command_runner.ok_or_else(|| {
            UsageError::new(
                ErrorKind::Configuration,
                "CLI usage reports are unavailable in this process",
            )
        })?;
        // One reused log file keeps periodic refreshes from filling agy's log directory.
        let log = env
            .home
            .join(".gemini")
            .join("antigravity-cli")
            .join("log")
            .join("herdr-usage.log");
        let output = run(
            Path::new(&credential.token),
            &["--log-file", &log.to_string_lossy(), "usage", "--json"],
            &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")],
            Duration::from_secs(config.timeout_seconds().max(30)),
        )?;
        let json = serde_json::from_slice(&output)
            .map_err(|_| UsageError::parse("agy returned a malformed usage report"))?;
        parse(&json)
    }
}

pub fn parse(json: &Value) -> Result<ProviderUsage, UsageError> {
    if json.get("status").and_then(Value::as_str) != Some("SUCCESS")
        || json.pointer("/command/name").and_then(Value::as_str) != Some("usage")
    {
        return Err(UsageError::new(
            ErrorKind::Api,
            "agy did not return a usage report; run agy to check its login",
        ));
    }
    let groups = json
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .ok_or_else(|| UsageError::parse("agy usage report has no quota groups"))?;
    let mut usage = ProviderUsage::new(ProviderId::Antigravity);
    usage.source = "agy CLI".into();
    usage.partial = groups.len() > 4;
    let mut windows = Vec::new();
    for (group_index, group) in groups.iter().take(4).enumerate() {
        let name = text(group.get("name")).unwrap_or_else(|| "Quota".into());
        let lower = name.to_lowercase();
        let family = if lower.contains("claude") || lower.contains("gpt") {
            "Claude/GPT".to_owned()
        } else {
            name.trim_end_matches(" Models")
                .trim_end_matches(" models")
                .to_owned()
        };
        // agy's default model group uses the same row names as the other providers.
        let primary = family == "Gemini";
        let buckets = group
            .get("buckets")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        usage.partial |= buckets.len() > 8;
        for bucket in buckets.iter().take(8) {
            if bucket.get("disabled").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let (Some(id), Some(remaining)) = (
                text(bucket.get("id")),
                finite(bucket.get("remaining_fraction")),
            ) else {
                usage.partial = true;
                continue;
            };
            let cadence = text(bucket.get("window"))
                .unwrap_or_else(|| id.clone())
                .to_lowercase();
            let seconds = if cadence.ends_with("5h") {
                Some(18_000)
            } else if cadence.ends_with("weekly") {
                Some(604_800)
            } else {
                None
            };
            let (id, label) = match (seconds, primary) {
                (Some(18_000), true) => ("session".into(), "5h".into()),
                (Some(_), true) => ("weekly".into(), "Weekly".into()),
                (Some(18_000), false) => (id, format!("{family} 5h")),
                (Some(_), false) => (id, format!("{family} weekly")),
                (None, _) => {
                    let name = text(bucket.get("name")).unwrap_or_else(|| id.clone());
                    (id, format!("{family} {name}"))
                }
            };
            let mut window = Window::new(id, label, (1.0 - remaining).clamp(0.0, 1.0) * 100.0);
            window.window_seconds = seconds;
            window.resets_at = reset(bucket.get("reset_time"));
            windows.push(((!primary, group_index, seconds.unwrap_or(u64::MAX)), window));
        }
    }
    windows.sort_by_key(|(key, _)| *key);
    usage.windows = windows.into_iter().map(|(_, window)| window).collect();
    if !usage.has_data() {
        return Err(UsageError::parse("agy usage report has no known quota"));
    }
    usage.update_legacy_fields();
    Ok(usage)
}
