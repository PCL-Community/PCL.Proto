//! 账号命令：档案管理、登录会话与第三方认证服务器探测。
//!
//! 档案读写会阻塞式锁住配置，所以统一放进 `spawn_blocking`。

use crate::config::manager::ConfigManager;
use serde::Serialize;

use crate::config::profiles as service;
use crate::config::profiles::blocking;
use crate::login::{self, LoginRequest, View};
use pcl_core::minecraft::profile::auth::{
    self, AuthError, AuthResult, AuthServerInfo,
};
use pcl_core::minecraft::profile::{McProfile, ProfileType, uuid::UuidMode};

/// UI-safe projection of a profile, mirroring `PCL.Core.Minecraft.Profile.Models.SafeProfile`.
///
/// Tokens and provider secrets stay in the backend; the webview only receives
/// identity and display fields.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafeProfile {
    pub profile_id: String,
    pub user_name: String,
    pub uuid: String,
    pub profile_type: ProfileType,
    pub description: String,
    pub server: Option<String>,
    pub server_name: Option<String>,
}

impl From<&McProfile> for SafeProfile {
    fn from(profile: &McProfile) -> Self {
        Self {
            profile_id: profile.profile_id.clone(),
            user_name: profile.user_name.clone(),
            uuid: profile.uuid.clone(),
            profile_type: profile.profile_type,
            description: profile.description.clone(),
            server: profile.server.clone(),
            server_name: profile.server_name.clone(),
        }
    }
}

/// 档案列表与当前选择，界面一次拿全。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileList {
    pub profiles: Vec<SafeProfile>,
    pub current: Option<String>,
}

impl ProfileList {
    fn load() -> AuthResult<Self> {
        let (profiles, current) = service::snapshot();
        Ok(Self {
            profiles: profiles.iter().map(SafeProfile::from).collect(),
            current,
        })
    }
}

#[tauri::command]
pub async fn get_profiles() -> Result<ProfileList, AuthError> {
    blocking(ProfileList::load).await
}

/// 选择档案；传 `null` 表示取消选择（CE 的“选择档案”按钮会清空当前档案）。
#[tauri::command]
pub async fn select_profile(profile_id: Option<String>) -> Result<ProfileList, AuthError> {
    blocking(move || {
        service::select(profile_id.as_deref())?;
        ProfileList::load()
    })
    .await
}

#[tauri::command]
pub async fn delete_profile(profile_id: String) -> Result<ProfileList, AuthError> {
    blocking(move || {
        service::remove(&profile_id)?;
        ProfileList::load()
    })
    .await
}

#[tauri::command]
pub async fn create_offline_profile(
    user_name: String,
    uuid_mode: UuidMode,
    custom_uuid: Option<String>,
) -> Result<ProfileList, AuthError> {
    let name = user_name.trim().to_owned();
    if name.is_empty() {
        return Err(AuthError::rejected(
            Some("invalid_player_id".into()),
            Some("玩家 ID 不能为空。".into()),
        ));
    }
    let uuid = uuid_mode.resolve(&name, custom_uuid.as_deref())?;
    blocking(move || {
        let mut profile = McProfile::offline(&name, &uuid);
        // CE 用随机 GUID 作为档案身份，UUID 相同也允许重复添加同名离线档案。
        profile.profile_id = service::new_profile_id();
        // 对照 CE 的 McLoginLegacyStart：离线档案的令牌就是 UUID。
        profile.access_token = uuid.clone();
        profile.client_token = uuid;
        service::add(profile, true)?;
        ProfileList::load()
    })
    .await
}

#[tauri::command]
pub async fn set_offline_uuid(
    profile_id: String,
    uuid_mode: UuidMode,
    custom_uuid: Option<String>,
) -> Result<ProfileList, AuthError> {
    let lookup = profile_id.clone();
    let profile = blocking(move || {
        service::find(&lookup).ok_or_else(|| {
            AuthError::new("profile_not_found", "The source profile does not exist.")
        })
    })
    .await?;
    let value = uuid_mode.resolve(&profile.user_name, custom_uuid.as_deref())?;
    blocking(move || {
        let mut updated = profile;
        updated.uuid = value.clone();
        updated.access_token = value;
        service::replace(&profile_id, updated)?;
        service::select(Some(&profile_id))?;
        ProfileList::load()
    })
    .await
}

/// 修改正版玩家 ID，对照 CE 的 `ProfileUi.EditProfileId` 微软分支。
#[tauri::command]
pub async fn rename_microsoft_profile(
    profile_id: String,
    user_name: String,
) -> Result<ProfileList, AuthError> {
    let name = auth::validate_minecraft_username(&user_name)?;
    let lookup = profile_id.clone();
    let profile = blocking(move || {
        service::find(&lookup).ok_or_else(|| {
            AuthError::new("profile_not_found", "The source profile does not exist.")
        })
    })
    .await?;
    if profile.profile_type != ProfileType::Microsoft {
        return Err(AuthError::configuration("只有正版账号能在启动器里改名"));
    }
    let provider = crate::secrets::microsoft_provider()?;
    let renamed = provider.change_name(&profile.access_token, name).await?;
    blocking(move || {
        let mut updated = profile;
        updated.user_name = renamed;
        service::replace(&profile_id, updated)?;
        service::select(Some(&profile_id))?;
        ProfileList::load()
    })
    .await
}

/// 探测第三方认证服务器：解析 API 地址并判断是否支持 OAuth 登录。
#[tauri::command]
pub async fn probe_auth_server(address: String) -> Result<AuthServerInfo, AuthError> {
    let client = ConfigManager::instance().api_client.http_client();
    auth::probe_server(&client, &address, |host| {
        crate::secrets::built_in_client_id(host).map(str::to_owned)
    })
    .await
}

#[tauri::command]
pub async fn start_login(request: LoginRequest) -> Result<String, AuthError> {
    login::start(request)
}

#[tauri::command]
pub async fn login_state(session_id: String) -> Result<View, AuthError> {
    login::view(&session_id)
        .ok_or_else(|| AuthError::new("session_not_found", "登录会话已结束，请重新登录。"))
}

#[tauri::command]
pub async fn cancel_login(session_id: String) {
    login::cancel(&session_id);
}

#[tauri::command]
pub async fn select_login_profile(
    session_id: String,
    candidate_id: Option<String>,
) -> Result<(), AuthError> {
    login::select(&session_id, candidate_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcl_core::minecraft::profile::OfflineSkin;

    #[test]
    fn safe_profile_never_exposes_tokens() {
        let mut profile = McProfile::microsoft("Player", "uuid", "access", "refresh", "xuid");
        profile.offline_skin = Some(OfflineSkin {
            image: "image".into(),
            slim: false,
        });
        let safe = SafeProfile::from(&profile);
        let value = serde_json::to_value(&safe).unwrap();
        assert_eq!(value["userName"], "Player");
        assert_eq!(value["profileType"], "microsoft");
        assert!(value.get("accessToken").is_none());
        assert!(value.get("refreshToken").is_none());
        assert!(value.get("xuid").is_none());
        assert!(value.get("offlineSkin").is_none());
    }
}
