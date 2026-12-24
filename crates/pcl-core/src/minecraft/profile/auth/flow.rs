//! Multi-provider authentication orchestration & interactive login sessions.
//!
//! Covers token reuse, validation, refresh (`invalid_grant` / `xsts_*` branching),
//! OAuth device-code polling with cancellation and `SlowDown` backoff, and
//! multi-profile selection — without any UI framework or storage coupling.

use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use super::oauth::{self, AuthorizeResult, DeviceCodeData, classify};
use super::{AuthError, AuthResult, AuthenticationResult, Candidate, authlib, connect};
use crate::minecraft::profile::{McProfile, ProfileType};

/// Error code emitted when a user cancels an interactive login flow.
pub const CANCELLED: &str = "login_cancelled";
/// Error code emitted when a headless login requires interactive user input.
pub const INTERACTION_REQUIRED: &str = "interaction_required";

/// Host-supplied dependencies for remote authentication flows.
#[derive(Clone)]
pub struct AuthContext {
    pub http_client: reqwest::Client,
    pub microsoft_client_id: Option<String>,
    pub connect_client_id: Arc<dyn Fn(Option<&str>, &str) -> Option<String> + Send + Sync>,
}

impl AuthContext {
    pub fn new(http_client: reqwest::Client) -> Self {
        Self {
            http_client,
            microsoft_client_id: None,
            connect_client_id: Arc::new(|explicit, _| {
                explicit
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
            }),
        }
    }

    pub fn with_microsoft_client_id(mut self, client_id: Option<String>) -> Self {
        self.microsoft_client_id = client_id;
        self
    }

    pub fn with_connect_client_id_resolver<F>(mut self, resolver: F) -> Self
    where
        F: Fn(Option<&str>, &str) -> Option<String> + Send + Sync + 'static,
    {
        self.connect_client_id = Arc::new(resolver);
        self
    }

    #[cfg(feature = "microsoft")]
    fn microsoft_provider(&self) -> AuthResult<super::microsoft::MicrosoftProvider> {
        let client_id = self
            .microsoft_client_id
            .as_deref()
            .unwrap_or_default();
        super::microsoft::MicrosoftProvider::new(self.http_client.clone(), client_id)
    }

    fn resolve_connect_client_id(&self, explicit: Option<&str>, server: &str) -> Option<String> {
        (self.connect_client_id)(explicit, server)
    }
}

/// Interactive login session status exposed to polling frontends.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum LoginView {
    #[default]
    Working,
    #[serde(rename_all = "camelCase")]
    DeviceCode {
        user_code: String,
        verification_uri: String,
        verification_uri_complete: Option<String>,
    },
    SelectProfile {
        candidates: Vec<Candidate>,
    },
    Succeeded,
    Failed {
        code: String,
        message: String,
    },
    Cancelled,
}

impl LoginView {
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            LoginView::Succeeded | LoginView::Failed { .. } | LoginView::Cancelled
        )
    }
}

/// Parameters for a login or refresh request.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoginRequest {
    pub profile_type: ProfileType,
    pub server: Option<String>,
    pub discovery_address: Option<String>,
    pub client_id: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub profile_id: Option<String>,
    pub force_refresh: bool,
    pub force_reselect_profile: bool,
}

/// Result of running [`authenticate`]: either the existing profile is still valid,
/// or a fresh [`AuthenticationResult`] should be persisted by the host.
#[derive(Clone, Debug)]
pub enum AuthOutcome {
    Reused(McProfile),
    Authenticated(AuthenticationResult),
}

#[derive(Default)]
pub struct LoginSession {
    view: Mutex<LoginView>,
    cancelled: AtomicBool,
    selection: Mutex<Option<oneshot::Sender<Option<String>>>>,
}

impl LoginSession {
    pub fn publish(&self, view: LoginView) {
        *self.view.lock().unwrap_or_else(|e| e.into_inner()) = view;
    }

    pub fn current(&self) -> LoginView {
        self.view.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
        if let Some(sender) = self
            .selection
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = sender.send(None);
        }
    }

    pub fn select(&self, candidate_id: Option<String>) -> AuthResult<()> {
        let sender = self
            .selection
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .ok_or_else(|| AuthError::new("session_not_found", "当前登录不需要选择角色。"))?;
        sender
            .send(candidate_id)
            .map_err(|_| AuthError::new("session_not_found", "登录会话已结束，请重新登录。"))
    }
}

/// Registry for interactive polling-based login sessions.
#[derive(Default)]
pub struct LoginSessionManager {
    sessions: Mutex<HashMap<String, Arc<LoginSession>>>,
}

impl LoginSessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Create and register a new session, spawning `task` to drive it to completion.
    pub fn spawn<F, Fut>(&self, task: F) -> String
    where
        F: FnOnce(Arc<LoginSession>) -> Fut + Send + 'static,
        Fut: Future<Output = AuthResult<()>> + Send + 'static,
    {
        let id = uuid::Uuid::new_v4().simple().to_string();
        let session = Arc::new(LoginSession::default());
        {
            let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
            sessions.retain(|_, existing| !existing.current().is_terminal());
            sessions.insert(id.clone(), session.clone());
        }
        tokio::spawn(async move {
            let view = match task(session.clone()).await {
                Ok(()) => LoginView::Succeeded,
                Err(error) if error.code == CANCELLED => LoginView::Cancelled,
                Err(error) => LoginView::Failed {
                    code: error.code,
                    message: error.message,
                },
            };
            session.publish(view);
        });
        id
    }

    /// Read current session status, removing finished sessions once observed.
    pub fn view(&self, session_id: &str) -> Option<LoginView> {
        let mut sessions = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let session = sessions.get(session_id)?.clone();
        let view = session.current();
        if view.is_terminal() {
            sessions.remove(session_id);
        }
        Some(view)
    }

    pub fn cancel(&self, session_id: &str) {
        let Some(session) = self
            .sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(session_id)
            .cloned()
        else {
            return;
        };
        session.cancel();
    }

    pub fn select(&self, session_id: &str, candidate_id: Option<String>) -> AuthResult<()> {
        let session = self
            .sessions
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(session_id)
            .cloned()
            .ok_or_else(|| AuthError::new("session_not_found", "登录会话已结束，请重新登录。"))?;
        session.select(candidate_id)
    }
}

/// Interactive vs headless execution channel for [`authenticate`].
pub enum AuthUi {
    Session(Arc<LoginSession>),
    Headless,
}

impl AuthUi {
    fn session(&self) -> Option<&Arc<LoginSession>> {
        match self {
            AuthUi::Session(session) => Some(session),
            AuthUi::Headless => None,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.session().is_some_and(|session| session.is_cancelled())
    }

    async fn device_code<F, Fut>(
        &self,
        data: &DeviceCodeData,
        poll: F,
    ) -> AuthResult<AuthorizeResult>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = AuthResult<AuthorizeResult>>,
    {
        let Some(session) = self.session() else {
            return Err(AuthError::new(
                INTERACTION_REQUIRED,
                "登录需要用户授权，请回到账号页面重新登录。",
            ));
        };
        session.publish(LoginView::DeviceCode {
            user_code: data.user_code.clone().unwrap_or_default(),
            verification_uri: data.verification_uri.clone().unwrap_or_default(),
            verification_uri_complete: data.verification_uri_complete.clone(),
        });
        if !sleep_cancellable(session, Duration::from_secs(2)).await {
            return Err(cancelled());
        }
        let mut interval = Duration::from_secs(data.poll_interval());
        loop {
            if session.is_cancelled() {
                return Err(cancelled());
            }
            match classify(poll().await?) {
                oauth::PollOutcome::Authorized(result) => return Ok(result),
                oauth::PollOutcome::Rejected(error) => return Err(error),
                oauth::PollOutcome::SlowDown => interval += Duration::from_secs(5),
                oauth::PollOutcome::Pending => {}
            }
            if !sleep_cancellable(session, interval).await {
                return Err(cancelled());
            }
        }
    }

    async fn select_profile(&self, candidates: Vec<Candidate>) -> AuthResult<Option<Candidate>> {
        let Some(session) = self.session() else {
            return Err(AuthError::new(
                INTERACTION_REQUIRED,
                "该账号有多个角色，请在账号页面重新登录以选择角色。",
            ));
        };
        let (sender, receiver) = oneshot::channel();
        *session.selection.lock().unwrap_or_else(|e| e.into_inner()) = Some(sender);
        session.publish(LoginView::SelectProfile {
            candidates: candidates.clone(),
        });
        let selected = receiver.await.unwrap_or(None);
        *session.selection.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if session.is_cancelled() {
            return Err(cancelled());
        }
        Ok(selected.and_then(|id| candidates.into_iter().find(|candidate| candidate.id == id)))
    }
}

async fn sleep_cancellable(session: &Arc<LoginSession>, duration: Duration) -> bool {
    let mut remaining = duration;
    let step = Duration::from_millis(200);
    while remaining > Duration::ZERO {
        if session.is_cancelled() {
            return false;
        }
        let sleep = step.min(remaining);
        tokio::time::sleep(sleep).await;
        remaining = remaining.saturating_sub(sleep);
    }
    !session.is_cancelled()
}

pub fn cancelled() -> AuthError {
    AuthError::new(CANCELLED, "用户取消了登录。")
}

/// Full multi-provider authentication flow: reuse valid tokens -> validate -> refresh -> login.
pub async fn authenticate(
    context: &AuthContext,
    request: &LoginRequest,
    existing: Option<&McProfile>,
    ui: &AuthUi,
) -> AuthResult<AuthOutcome> {
    let profile_type = request.profile_type;
    if profile_type == ProfileType::Offline {
        return Err(AuthError::configuration("离线档案不需要远程认证"));
    }
    let existing = existing.filter(|profile| profile.profile_type == profile_type);
    let interactive = ui.session().is_some();

    // 1. Reuse unexpired tokens directly.
    if let Some(profile) = existing {
        if !request.force_refresh
            && matches!(
                profile_type,
                ProfileType::Microsoft | ProfileType::YggdrasilConnect
            )
            && !profile.is_expired()
            && !profile.access_token.is_empty()
        {
            return Ok(AuthOutcome::Reused(profile.clone()));
        }
        // 2. Validate Authlib token before attempting refresh.
        if profile_type == ProfileType::Authlib
            && !request.force_refresh
            && !request.force_reselect_profile
        {
            let valid = match authlib_provider(context, profile) {
                Ok(provider) => {
                    provider
                        .validate(&profile.access_token, &profile.client_token)
                        .await
                }
                Err(error) => {
                    log::warn!("验证第三方档案失败，将尝试刷新：{error}");
                    false
                }
            };
            if valid {
                return Ok(AuthOutcome::Reused(profile.clone()));
            }
        }
    }

    // 3. Try refreshing the existing profile.
    let mut refreshed = None;
    if let Some(profile) = existing
        && !request.force_refresh
        && (!request.force_reselect_profile || profile_type != ProfileType::Authlib)
    {
        match refresh(context, profile, request, ui).await {
            Ok(result) => refreshed = Some(result),
            Err(error) => {
                if error.is_xsts() {
                    return Err(error);
                }
                log::warn!("刷新档案失败，将尝试重新认证：{error}");
                let has_credentials = profile_type == ProfileType::Authlib
                    && profile
                        .login_name
                        .as_deref()
                        .is_some_and(|name| !name.is_empty())
                    && profile
                        .password
                        .as_deref()
                        .is_some_and(|password| !password.is_empty());
                if !interactive && !error.is_invalid_grant() && !has_credentials {
                    return Err(error);
                }
            }
        }
    }

    // 4. Re-authenticate when refresh was unavailable or rejected.
    let result = match refreshed {
        Some(result) => result,
        None => match profile_type {
            ProfileType::Microsoft => microsoft_login(context, ui).await?,
            ProfileType::Authlib => authlib_login(context, request, ui).await?,
            ProfileType::YggdrasilConnect => {
                connect_login(context, request, existing, ui).await?
            }
            ProfileType::Offline => return Err(AuthError::configuration("离线档案不需要远程认证")),
        },
    };

    if ui.is_cancelled() {
        return Err(cancelled());
    }
    Ok(AuthOutcome::Authenticated(result))
}

/// Non-interactive pre-launch authentication check/refresh.
pub async fn authenticate_headless(
    context: &AuthContext,
    profile: &McProfile,
    force_refresh: bool,
) -> AuthResult<AuthOutcome> {
    let request = LoginRequest {
        profile_type: profile.profile_type,
        server: profile.server.clone(),
        discovery_address: profile.discovery_address.clone(),
        client_id: None,
        username: profile.login_name.clone(),
        password: profile.password.clone(),
        profile_id: Some(profile.profile_id.clone()),
        force_refresh,
        force_reselect_profile: false,
    };
    authenticate(context, &request, Some(profile), &AuthUi::Headless).await
}

/// Force-exchange a Microsoft refresh token for fresh Minecraft credentials.
#[cfg(feature = "microsoft")]
pub async fn refresh_microsoft(
    context: &AuthContext,
    refresh_token: &str,
) -> AuthResult<AuthenticationResult> {
    let provider = context.microsoft_provider()?;
    let oauth = provider.refresh_oauth(refresh_token).await?;
    provider.complete(&oauth).await
}

async fn microsoft_login(context: &AuthContext, ui: &AuthUi) -> AuthResult<AuthenticationResult> {
    #[cfg(feature = "microsoft")]
    {
        let provider = context.microsoft_provider()?;
        let data = provider.device_code().await?;
        let oauth = ui
            .device_code(&data, || provider.poll_device_code(&data))
            .await?;
        provider.complete(&oauth).await
    }
    #[cfg(not(feature = "microsoft"))]
    {
        let _ = (context, ui);
        Err(AuthError::configuration(
            "Microsoft authentication feature is disabled",
        ))
    }
}

async fn authlib_login(
    context: &AuthContext,
    request: &LoginRequest,
    ui: &AuthUi,
) -> AuthResult<AuthenticationResult> {
    let server = request
        .server
        .as_deref()
        .filter(|server| !server.trim().is_empty())
        .ok_or_else(|| AuthError::configuration("第三方登录需要填写认证服务器地址"))?;
    let username = request.username.clone().unwrap_or_default();
    let password = request.password.clone().unwrap_or_default();
    let api_root = authlib::resolve_api_location(&context.http_client, server).await;
    let provider = authlib::AuthlibProvider::new(context.http_client.clone(), &api_root)?;
    match provider
        .login(&username, &password, request.force_reselect_profile)
        .await?
    {
        authlib::Login::Finished(result) => Ok(*result),
        authlib::Login::SelectProfile {
            candidates,
            access_token,
            client_token,
        } => {
            let Some(candidate) = ui.select_profile(candidates).await? else {
                return Err(cancelled());
            };
            provider
                .select(
                    &access_token,
                    &client_token,
                    &candidate,
                    &username,
                    &password,
                )
                .await
        }
    }
}

async fn connect_login(
    context: &AuthContext,
    request: &LoginRequest,
    existing: Option<&McProfile>,
    ui: &AuthUi,
) -> AuthResult<AuthenticationResult> {
    let discovery = request
        .discovery_address
        .as_deref()
        .filter(|address| !address.trim().is_empty())
        .ok_or_else(|| AuthError::configuration("Yggdrasil Connect 缺少发现地址"))?
        .to_owned();
    let client_id = context.resolve_connect_client_id(
        request.client_id.as_deref(),
        request.server.as_deref().unwrap_or(&discovery),
    );
    let client = connect::Connect::new(
        context.http_client.clone(),
        &discovery,
        client_id.as_deref(),
        request.server.as_deref(),
    )
    .await?;
    let data = client.device_code().await?;
    let oauth = ui
        .device_code(&data, || client.poll_device_code(&data))
        .await?;
    match client
        .complete(&oauth, existing, false, request.force_reselect_profile)
        .await?
    {
        connect::Login::Finished(result) => Ok(*result),
        connect::Login::SelectProfile { candidates, oauth } => {
            let Some(candidate) = ui.select_profile(candidates).await? else {
                return Err(cancelled());
            };
            client.select(&oauth, &candidate).await
        }
    }
}

async fn refresh(
    context: &AuthContext,
    profile: &McProfile,
    request: &LoginRequest,
    ui: &AuthUi,
) -> AuthResult<AuthenticationResult> {
    match profile.profile_type {
        ProfileType::Microsoft => {
            #[cfg(feature = "microsoft")]
            {
                refresh_microsoft(context, &profile.refresh_token).await
            }
            #[cfg(not(feature = "microsoft"))]
            {
                Err(AuthError::configuration(
                    "Microsoft authentication feature is disabled",
                ))
            }
        }
        ProfileType::Authlib => {
            let provider = authlib_provider(context, profile)?;
            provider.refresh(profile).await
        }
        ProfileType::YggdrasilConnect => {
            let discovery = profile.discovery_address.clone().ok_or_else(|| {
                AuthError::configuration("Yggdrasil Connect profile has no discovery address.")
            })?;
            let client_id = context.resolve_connect_client_id(
                request.client_id.as_deref(),
                profile.server.as_deref().unwrap_or(&discovery),
            );
            let client = connect::Connect::new(
                context.http_client.clone(),
                &discovery,
                client_id.as_deref(),
                profile.server.as_deref(),
            )
            .await?;
            let oauth = client.refresh_oauth(&profile.refresh_token).await?;
            match client.complete(&oauth, Some(profile), true, false).await? {
                connect::Login::Finished(result) => Ok(*result),
                connect::Login::SelectProfile { candidates, oauth } => {
                    match candidates
                        .iter()
                        .find(|candidate| candidate.id == profile.uuid)
                    {
                        Some(candidate) => client.select(&oauth, candidate).await,
                        None => {
                            let Some(candidate) = ui.select_profile(candidates).await? else {
                                return Err(cancelled());
                            };
                            client.select(&oauth, &candidate).await
                        }
                    }
                }
            }
        }
        ProfileType::Offline => Err(AuthError::configuration(
            "Profile type 'offline' does not require remote authentication.",
        )),
    }
}

fn authlib_provider(
    context: &AuthContext,
    profile: &McProfile,
) -> AuthResult<authlib::AuthlibProvider> {
    authlib::AuthlibProvider::new(
        context.http_client.clone(),
        profile
            .server
            .as_deref()
            .filter(|server| !server.trim().is_empty())
            .ok_or_else(|| AuthError::configuration("Authlib profile has no server."))?,
    )
}
