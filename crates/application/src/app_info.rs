use std::fmt::{Display, Formatter};

const APPLICATION_NAME: &str = "Timbre";
const APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Default)]
pub struct AppService;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    name: String,
    version: String,
    sample_rate_hz: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppInfoError {
    EmptyName,
    EmptyVersion,
    InvalidSampleRate,
}

impl AppService {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    pub fn get_app_info(&self) -> Result<AppInfo, AppInfoError> {
        AppInfo::new(
            APPLICATION_NAME,
            APPLICATION_VERSION,
            super::project_sample_rate_hz(),
        )
    }
}

impl AppInfo {
    fn new(name: &str, version: &str, sample_rate_hz: u32) -> Result<Self, AppInfoError> {
        if name.trim().is_empty() {
            return Err(AppInfoError::EmptyName);
        }
        if version.trim().is_empty() {
            return Err(AppInfoError::EmptyVersion);
        }
        if sample_rate_hz == 0 {
            return Err(AppInfoError::InvalidSampleRate);
        }

        Ok(Self {
            name: name.to_owned(),
            version: version.to_owned(),
            sample_rate_hz,
        })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }
}

impl AppInfoError {
    #[must_use]
    pub const fn stable_code(self) -> &'static str {
        match self {
            Self::EmptyName => "APP_INFO_EMPTY_NAME",
            Self::EmptyVersion => "APP_INFO_EMPTY_VERSION",
            Self::InvalidSampleRate => "APP_INFO_INVALID_SAMPLE_RATE",
        }
    }
}

impl Display for AppInfoError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyName => formatter.write_str("application name must not be empty"),
            Self::EmptyVersion => formatter.write_str("application version must not be empty"),
            Self::InvalidSampleRate => {
                formatter.write_str("application sample rate must be greater than zero")
            }
        }
    }
}

impl std::error::Error for AppInfoError {}

#[cfg(test)]
mod tests {
    use super::{AppInfo, AppInfoError, AppService};

    #[test]
    fn app_service_returns_canonical_application_info() {
        let info = AppService::new().get_app_info().expect("valid app info");

        assert_eq!(info.name(), "Timbre");
        assert_eq!(info.version(), "0.2.0");
        assert_eq!(info.sample_rate_hz(), 48_000);
    }

    #[test]
    fn app_info_rejects_invalid_values() {
        assert_eq!(
            AppInfo::new("", "1.0.0", 48_000),
            Err(AppInfoError::EmptyName)
        );
        assert_eq!(
            AppInfo::new("Timbre", "", 48_000),
            Err(AppInfoError::EmptyVersion)
        );
        assert_eq!(
            AppInfo::new("Timbre", "1.0.0", 0),
            Err(AppInfoError::InvalidSampleRate)
        );
    }
}
