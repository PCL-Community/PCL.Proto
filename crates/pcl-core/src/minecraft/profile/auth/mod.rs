//! Authentication providers, mirroring `PCL.Core.Minecraft.Profile.Authentication`.
//!
//! CE hides the Microsoft six-step protocol and the two Yggdrasil flavours behind
//! `IAuthenticateProvider`. Proto keeps the same provider split, but the interactive
//! parts (device-code dialog, profile picker) live in [`session`] rather than in WPF
//! dialogs, so a provider is a plain set of async functions.

pub mod authlib;
pub mod connect;
pub mod flow;
#[cfg(feature = "microsoft")]
pub mod microsoft;
pub mod oauth;
pub mod yggdrasil;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::minecraft::profile::{McProfile, ProfileType};

pub type AuthResult<T> = Result<T, AuthError>;

/// Authentication failure carrying a stable machine-readable code.
///
/// Mirrors `IdentityModelException`: the UI maps `code` (`xsts_2148916233`,
/// `minecraft_not_owned`, `profile_not_created`, `invalid_grant`, ...) onto a
/// localized dialog, while `message` keeps the detail for logs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthError {
    pub code: String,
    pub message: String,
}

impl AuthError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// 认证服务器返回的错误（CE 的 `IdentityModelAuthenticationException`）。
    pub fn rejected(code: Option<String>, message: Option<String>) -> Self {
        Self::new(
            code.unwrap_or_else(|| "invalid_response".into()),
            message.unwrap_or_else(|| "The authentication server rejected the request.".into()),
        )
    }

    /// 配置缺失或非法（CE 的 `IdentityModelConfigurationException`）。
    pub fn configuration(message: impl Into<String>) -> Self {
        Self::new("configuration_error", message)
    }

    /// 网络或响应解析失败。
    pub fn network(message: impl Into<String>) -> Self {
        Self::new("network_error", message)
    }

    /// 刷新令牌已失效：唯一一种可以直接退回完整登录的刷新失败（CE 的 `invalid_grant`）。
    pub fn is_invalid_grant(&self) -> bool {
        self.code.eq_ignore_ascii_case("invalid_grant")
    }

    /// XSTS 账号级错误需要专门的用户指引，不能靠重新登录恢复。
    pub fn is_xsts(&self) -> bool {
        self.code.to_ascii_lowercase().starts_with("xsts_")
    }
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AuthError {}

impl From<reqwest::Error> for AuthError {
    fn from(error: reqwest::Error) -> Self {
        Self::network(error.to_string())
    }
}

/// One selectable player profile offered by an authentication server.
///
/// Mirrors `AuthenticationCandidate`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub name: String,
}

/// Successful authentication, mirroring `AuthenticationResult`.
#[derive(Clone, Debug)]
pub struct AuthenticationResult {
    pub profile_type: ProfileType,
    pub user_name: String,
    pub uuid: String,
    pub access_token: String,
    pub refresh_token: String,
    pub client_token: String,
    pub token_type: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub server: Option<String>,
    pub server_name: Option<String>,
    pub login_name: Option<String>,
    pub password: Option<String>,
    pub discovery_address: Option<String>,
    /// Proto-only: `${auth_xuid}` launch argument for Microsoft profiles.
    pub xuid: Option<String>,
}

impl AuthenticationResult {
    /// CE 的 `ProfileService.ApplyAuthenticationResult`：写回档案字段，
    /// `None` 表示服务器没有提供该字段，保留档案原有值。
    pub fn apply_to(&self, profile: &mut McProfile) {
        profile.profile_type = self.profile_type;
        profile.user_name = self.user_name.clone();
        profile.uuid = self.uuid.clone();
        profile.access_token = self.access_token.clone();
        profile.refresh_token = self.refresh_token.clone();
        profile.client_token = self.client_token.clone();
        profile.token_type = self.token_type.clone();
        profile.expires_at = self.expires_at;
        if self.server.is_some() {
            profile.server = self.server.clone();
        }
        if self.server_name.is_some() {
            profile.server_name = self.server_name.clone();
        }
        if self.login_name.is_some() {
            profile.login_name = self.login_name.clone();
        }
        if self.password.is_some() {
            profile.password = self.password.clone();
        }
        if self.discovery_address.is_some() {
            profile.discovery_address = self.discovery_address.clone();
        }
        if self.xuid.is_some() {
            profile.xuid = self.xuid.clone();
        }
    }
}

/// Result of probing a third-party authentication server for authlib-injector
/// and Yggdrasil Connect (OAuth) capabilities.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthServerInfo {
    /// API root after following `X-Authlib-Injector-Api-Location`.
    pub api_location: String,
    pub server_name: Option<String>,
    /// Whether Yggdrasil Connect (OAuth) login is supported.
    pub oauth_supported: bool,
    pub discovery_address: Option<String>,
    pub client_id: Option<String>,
    /// Server homepage URL derived from the API root.
    pub website: Option<String>,
}

/// Validate a Minecraft Java Edition player username (3..=16 ASCII alphanumeric or `_`).
pub fn validate_minecraft_username(name: &str) -> AuthResult<&str> {
    let trimmed = name.trim();
    if !(3..=16).contains(&trimmed.chars().count())
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(AuthError::rejected(
            Some("invalid_player_id".into()),
            Some("玩家 ID 只能是 3 到 16 位的字母、数字或下划线。".into()),
        ));
    }
    Ok(trimmed)
}

/// Probe a third-party authentication server to resolve its API root, name, and OAuth metadata.
pub async fn probe_server<F>(
    client: &reqwest::Client,
    address: &str,
    built_in_client_id: F,
) -> AuthResult<AuthServerInfo>
where
    F: Fn(&str) -> Option<String>,
{
    let address = address.trim();
    let api_location = authlib::resolve_api_location(client, address).await;
    let normalized = authlib::normalize_server(&api_location)?;
    let built_in = reqwest::Url::parse(&normalized)
        .ok()
        .and_then(|url| url.host_str().and_then(|host| built_in_client_id(host)));
    let server_name = authlib::server_name(client, &normalized).await;
    let discovery = fetch_discovery(client, &normalized).await;
    let resolved = match &discovery {
        Some(discovery_address) => connect::initialize(client, discovery_address, built_in.as_deref())
            .await
            .ok(),
        None => None,
    };
    Ok(AuthServerInfo {
        website: reqwest::Url::parse(&normalized)
            .ok()
            .map(|url| format!("{}://{}/", url.scheme(), url.host_str().unwrap_or_default())),
        api_location: normalized,
        server_name,
        oauth_supported: built_in.is_some() || resolved.is_some(),
        discovery_address: resolved
            .as_ref()
            .map(|metadata| metadata.address.clone())
            .or(discovery),
        client_id: resolved
            .as_ref()
            .map(|metadata| metadata.client_id.clone())
            .or(built_in),
    })
}

async fn fetch_discovery(client: &reqwest::Client, api_root: &str) -> Option<String> {
    let response = client.get(api_root).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let metadata: serde_json::Value = response.json().await.ok()?;
    connect::discovery_address_of(&metadata)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_drive_ui_branches() {
        assert!(AuthError::new("xsts_2148916233", "no xbox").is_xsts());
        assert!(!AuthError::new("invalid_grant", "expired").is_xsts());
        assert!(AuthError::new("invalid_grant", "expired").is_invalid_grant());
    }

    #[test]
    fn result_keeps_existing_fields_the_server_omits() {
        let mut profile = McProfile::authlib(
            "https://example.org/api/yggdrasil",
            "Example",
            "token",
            "uuid",
            "Player",
        );
        profile.password = Some("secret".into());
        let result = AuthenticationResult {
            profile_type: ProfileType::Authlib,
            user_name: "Player2".into(),
            uuid: "uuid".into(),
            access_token: "token2".into(),
            refresh_token: String::new(),
            client_token: "client".into(),
            token_type: "Bearer".into(),
            expires_at: None,
            server: None,
            server_name: None,
            login_name: None,
            password: None,
            discovery_address: None,
            xuid: None,
        };
        result.apply_to(&mut profile);
        assert_eq!(profile.access_token, "token2");
        assert_eq!(profile.user_name, "Player2");
        assert_eq!(profile.server_name.as_deref(), Some("Example"));
        assert_eq!(profile.password.as_deref(), Some("secret"));
    }
}
