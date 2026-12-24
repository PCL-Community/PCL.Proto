//! Tauri adapter around `pcl_core::minecraft::profile::auth::flow`.
//!
//! Binds PCL.Proto's `ConfigManager` profile persistence and built-in OAuth client IDs
//! to core's provider-agnostic authentication orchestrator and session manager.

use std::sync::LazyLock;

use crate::config::manager::ConfigManager;
use crate::config::profiles::{self as service, blocking};
use pcl_core::minecraft::profile::auth::flow::{
    self, AuthContext, AuthOutcome, AuthUi, LoginSessionManager,
};
use pcl_core::minecraft::profile::auth::{AuthError, AuthResult};
use pcl_core::minecraft::profile::{McProfile, ProfileType};

pub use pcl_core::minecraft::profile::auth::flow::{LoginRequest, LoginView as View};

static SESSIONS: LazyLock<LoginSessionManager> = LazyLock::new(LoginSessionManager::new);

fn auth_context() -> AuthContext {
    AuthContext::new(ConfigManager::instance().api_client.http_client())
        .with_microsoft_client_id(crate::secrets::MS_CLIENT_ID.clone())
        .with_connect_client_id_resolver(|explicit, server| {
            crate::secrets::connect_client_id(explicit, server)
        })
}

async fn persist_outcome(
    outcome: AuthOutcome,
    existing: Option<McProfile>,
) -> AuthResult<McProfile> {
    match outcome {
        AuthOutcome::Reused(profile) => {
            let id = profile.profile_id.clone();
            blocking(move || {
                service::select(Some(&id))?;
                Ok(profile)
            })
            .await
        }
        AuthOutcome::Authenticated(result) => {
            blocking(move || {
                let matched = existing.or_else(|| service::find_matching(&result));
                service::apply(&result, matched.as_ref(), true)
            })
            .await
        }
    }
}

/// 启动前的档案认证：不做任何交互，需要用户介入时返回错误。
pub async fn login_for_launch(profile: &McProfile, force_refresh: bool) -> AuthResult<McProfile> {
    let context = auth_context();
    let outcome = flow::authenticate_headless(&context, profile, force_refresh).await?;
    persist_outcome(outcome, Some(profile.clone())).await
}

/// 强制换一份新的微软令牌并写回档案。
pub async fn refresh_microsoft(profile: &McProfile) -> AuthResult<McProfile> {
    let context = auth_context();
    let result = flow::refresh_microsoft(&context, &profile.refresh_token).await?;
    let existing = profile.clone();
    blocking(move || service::apply(&result, Some(&existing), true)).await
}

/// 新建一个登录会话并返回会话 ID。
pub fn start(request: LoginRequest) -> AuthResult<String> {
    if request.profile_type == ProfileType::Offline {
        return Err(AuthError::configuration("离线档案不需要远程认证"));
    }
    Ok(SESSIONS.spawn(move |session| async move {
        let existing = match request.profile_id.clone() {
            Some(id) => blocking(move || Ok(service::find(&id))).await?,
            None => None,
        };
        let context = auth_context();
        let ui = AuthUi::Session(session);
        let outcome = flow::authenticate(&context, &request, existing.as_ref(), &ui).await?;
        persist_outcome(outcome, existing).await?;
        Ok(())
    }))
}

/// 读取会话状态；已结束的会话在读完后清理。
pub fn view(session_id: &str) -> Option<View> {
    SESSIONS.view(session_id)
}

pub fn cancel(session_id: &str) {
    SESSIONS.cancel(session_id);
}

/// 提交角色选择；`candidate_id` 为空表示取消。
pub fn select(session_id: &str, candidate_id: Option<String>) -> AuthResult<()> {
    SESSIONS.select(session_id, candidate_id)
}
