use std::fmt::{Display, Formatter};

use serde::{Deserialize, Deserializer, Serialize};

use crate::DomainError;

macro_rules! domain_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn parse(value: impl Into<String>) -> Result<Self, DomainError> {
                let value = value.into();
                if is_project_uuid(&value) {
                    Ok(Self(value.to_ascii_lowercase()))
                } else {
                    Err(DomainError::InvalidId {
                        kind: stringify!($name),
                        value,
                    })
                }
            }

            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = String::deserialize(deserializer)?;
                Self::parse(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

domain_id!(ProjectId);
domain_id!(AssetId);
domain_id!(ClipId);
domain_id!(TrackId);
domain_id!(CharacterId);
domain_id!(RightsRecordId);

fn is_project_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for index in [8, 13, 18, 23] {
        if bytes[index] != b'-' {
            return false;
        }
    }
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            continue;
        }
        if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    matches!(bytes[14], b'1'..=b'5') && matches!(bytes[19], b'8' | b'9' | b'a' | b'A' | b'b' | b'B')
}

#[cfg(test)]
mod tests {
    use crate::{AssetId, ClipId, DomainError, ProjectId};

    #[test]
    fn ids_accept_schema_compatible_uuid_values_and_normalize_case() {
        let id = ProjectId::parse("550E8400-E29B-41D4-A716-446655440000").expect("valid uuid");
        assert_eq!(id.as_str(), "550e8400-e29b-41d4-a716-446655440000");
    }

    #[test]
    fn ids_reject_unknown_uuid_major_and_wrong_variant() {
        assert!(matches!(
            AssetId::parse("550e8400-e29b-61d4-a716-446655440000"),
            Err(DomainError::InvalidId { .. })
        ));
        assert!(matches!(
            ClipId::parse("550e8400-e29b-41d4-7716-446655440000"),
            Err(DomainError::InvalidId { .. })
        ));
    }
}
