use crate::types::SecretStatuses;
use keyring::{Entry, Error as KeyringError};

const SERVICE_NAME: &str = "io.communicore.launcher";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKey {
    GeminiApiKey,
    TodoistApiToken,
    AirlabsApiKey,
    FlightawareApiKey,
    CalendarIcsUrl,
}

impl SecretKey {
    pub fn from_service_id(service: &str) -> Result<Self, String> {
        match service.trim().to_ascii_lowercase().as_str() {
            "gemini" => Ok(Self::GeminiApiKey),
            "todoist" => Ok(Self::TodoistApiToken),
            "airlabs" => Ok(Self::AirlabsApiKey),
            "flightaware" => Ok(Self::FlightawareApiKey),
            "calendar_ics" | "calendarics" => Ok(Self::CalendarIcsUrl),
            other => Err(format!("Unknown secret service: {other}")),
        }
    }

    fn account_name(self) -> &'static str {
        match self {
            Self::GeminiApiKey => "gemini_api_key",
            Self::TodoistApiToken => "todoist_api_token",
            Self::AirlabsApiKey => "airlabs_api_key",
            Self::FlightawareApiKey => "flightaware_api_key",
            Self::CalendarIcsUrl => "calendar_ics_url",
        }
    }
}

fn entry_for(key: SecretKey) -> Result<Entry, String> {
    Entry::new(SERVICE_NAME, key.account_name())
        .map_err(|err| format!("Failed to access GNOME Keyring entry: {err}"))
}

pub fn store_secret(key: SecretKey, value: &str) -> Result<(), String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("Secret value cannot be empty.".to_string());
    }
    let entry = entry_for(key)?;
    entry
        .set_password(trimmed)
        .map_err(|err| format!("Failed to store secret in GNOME Keyring: {err}"))
}

pub fn get_secret(key: SecretKey) -> Result<Option<String>, String> {
    let entry = entry_for(key)?;
    match entry.get_password() {
        Ok(secret) => {
            let trimmed = secret.trim().to_string();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed))
            }
        }
        Err(KeyringError::NoEntry) => Ok(None),
        Err(err) => Err(format!("Failed to read secret from GNOME Keyring: {err}")),
    }
}

pub fn has_secret(key: SecretKey) -> Result<bool, String> {
    Ok(get_secret(key)?.is_some())
}

pub fn delete_secret(key: SecretKey) -> Result<(), String> {
    let entry = entry_for(key)?;
    match entry.delete_credential() {
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(err) => Err(format!("Failed to delete secret from GNOME Keyring: {err}")),
    }
}

pub fn get_all_secret_statuses() -> SecretStatuses {
    SecretStatuses {
        gemini: has_secret(SecretKey::GeminiApiKey).unwrap_or(false),
        todoist: has_secret(SecretKey::TodoistApiToken).unwrap_or(false),
        airlabs: has_secret(SecretKey::AirlabsApiKey).unwrap_or(false),
        flightaware: has_secret(SecretKey::FlightawareApiKey).unwrap_or(false),
        calendar_ics: has_secret(SecretKey::CalendarIcsUrl).unwrap_or(false),
    }
}

pub fn store_gemini_api_key(api_key: &str) -> Result<(), String> {
    store_secret(SecretKey::GeminiApiKey, api_key)
}

pub fn get_gemini_api_key() -> Result<Option<String>, String> {
    get_secret(SecretKey::GeminiApiKey)
}

pub fn has_gemini_api_key() -> Result<bool, String> {
    has_secret(SecretKey::GeminiApiKey)
}

pub fn delete_gemini_api_key() -> Result<(), String> {
    delete_secret(SecretKey::GeminiApiKey)
}

pub fn store_todoist_api_token(token: &str) -> Result<(), String> {
    store_secret(SecretKey::TodoistApiToken, token)
}

pub fn get_todoist_api_token() -> Result<Option<String>, String> {
    get_secret(SecretKey::TodoistApiToken)
}

pub fn has_todoist_api_token() -> Result<bool, String> {
    has_secret(SecretKey::TodoistApiToken)
}

pub fn delete_todoist_api_token() -> Result<(), String> {
    delete_secret(SecretKey::TodoistApiToken)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_blank_secret() {
        assert!(store_secret(SecretKey::GeminiApiKey, "   ").is_err());
    }

    #[test]
    fn secret_key_names_and_lookup_are_stable() {
        assert_eq!(SecretKey::GeminiApiKey.account_name(), "gemini_api_key");
        assert_eq!(SecretKey::TodoistApiToken.account_name(), "todoist_api_token");
        assert_eq!(SecretKey::AirlabsApiKey.account_name(), "airlabs_api_key");
        assert_eq!(SecretKey::FlightawareApiKey.account_name(), "flightaware_api_key");
        assert_eq!(SecretKey::from_service_id("airlabs").unwrap(), SecretKey::AirlabsApiKey);
        assert!(SecretKey::from_service_id("unknown").is_err());
    }
}
