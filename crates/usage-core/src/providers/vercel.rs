use super::reset;
use crate::{
    credentials, http, model::Credits, Config, Credential, Environment, ErrorKind, HttpTransport,
    ProviderId, ProviderUsage, UsageError, UsageProvider, Window,
};
use serde_json::Value;
use time::OffsetDateTime;

pub struct Vercel;
impl UsageProvider for Vercel {
    fn id(&self) -> ProviderId {
        ProviderId::Vercel
    }
    fn credentials(&self, config: &Config, env: &Environment) -> Result<Credential, UsageError> {
        credentials::vercel(config, env)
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
            .vercel
            .endpoint
            .as_deref()
            .unwrap_or("https://ai-gateway.vercel.sh/v1/credits");
        let bearer = credential.bearer();
        let response = transport.get(
            endpoint,
            &[
                ("Authorization", bearer.as_str()),
                ("Accept", "application/json"),
            ],
        )?;
        parse(&http::json_response(response, now)?)
    }
}

pub fn parse(json: &Value) -> Result<ProviderUsage, UsageError> {
    let malformed = || UsageError::parse("Vercel returned an unrecognized Token Pass response");
    let pass = match json.get("token_pass") {
        None | Some(Value::Null) => {
            return Err(UsageError::new(
                ErrorKind::Api,
                "This Vercel team has no active Token Pass",
            ))
        }
        Some(pass) if pass.is_object() => pass,
        Some(_) => return Err(malformed()),
    };
    // Amounts are non-negative decimal strings; null means Vercel could not compute one.
    let amount = |value: Option<&Value>| -> Result<Option<f64>, UsageError> {
        match value {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text))
                if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit() || c == '.') =>
            {
                text.parse::<f64>()
                    .ok()
                    .filter(|amount| amount.is_finite())
                    .map(Some)
                    .ok_or_else(malformed)
            }
            Some(_) => Err(malformed()),
        }
    };
    let mut usage = ProviderUsage::new(ProviderId::Vercel);
    usage.source = "AI Gateway API".into();
    let remaining = amount(pass.get("remaining"))?;
    let monthly_reset = reset(pass.get("resets_at")).ok_or_else(malformed)?;
    if let Some(window) = pass.get("window").filter(|window| !window.is_null()) {
        let limit = amount(window.get("limit"))?.ok_or_else(malformed)?;
        let used = amount(window.get("used"))?.ok_or_else(malformed)?;
        let window_reset = match window.get("resets_at") {
            None | Some(Value::Null) => None,
            value => Some(reset(value).ok_or_else(malformed)?),
        };
        if limit > 0.0 {
            // Monthly credit can run out before the 5-hour window does.
            let monthly_left =
                remaining.filter(|left| *left < limit && *left <= (limit - used).max(0.0));
            let spent = monthly_left.map_or(used, |left| limit - left);
            let mut quota = Window::new("session", "5h", (100.0 * spent / limit).clamp(0.0, 100.0));
            quota.window_seconds = Some(18_000);
            quota.resets_at = if monthly_left.is_some() {
                Some(monthly_reset.clone())
            } else {
                window_reset
            };
            quota.used = Some(used);
            quota.limit = Some(limit);
            quota.unit = Some("USD".into());
            usage.windows.push(quota);
        }
    }
    // `granted` is undocumented, so a missing or odd value only leaves out the monthly window.
    let granted = amount(pass.get("granted"))
        .ok()
        .flatten()
        .filter(|granted| *granted > 0.0);
    if let (Some(granted), Some(left)) = (granted, remaining) {
        let used = (granted - left).max(0.0);
        let mut monthly = Window::new("monthly", "Monthly", (100.0 * used / granted).min(100.0));
        monthly.resets_at = Some(monthly_reset);
        monthly.used = Some(used);
        monthly.limit = Some(granted);
        monthly.unit = Some("USD".into());
        usage.windows.push(monthly);
    }
    usage.credits = remaining.map(|balance| Credits {
        balance: Some(balance),
        unlimited: false,
        currency: Some("USD".into()),
    });
    usage.update_legacy_fields();
    Ok(usage)
}
