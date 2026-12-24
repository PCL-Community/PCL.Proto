//! Launch lifecycle controller and shared game-launch preparation pipeline.
//!
//! Coordinates single-active-launch cancellation, target server resolution,
//! natives/assets/authlib/offline-skin preparation, and session handoff so any
//! launcher frontend (Tauri, GPUI, CLI) can reuse the exact same launch flow.

use std::{
    future::Future,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use tokio::sync::watch;

use crate::{
    io::download::DownloadManager,
    minecraft::{
        launch::{
            authlib,
            launcher::{AuthlibAgent, LaunchOption},
            offline_skin::{self, SkinServer},
        },
        profile::ProfileType,
    },
};

pub const LAUNCH_CANCELLED: &str = "Launch cancelled";

/// Cancellation token for an active launch attempt.
#[derive(Clone)]
pub struct LaunchTicket {
    cancelled: Arc<AtomicBool>,
    receiver: watch::Receiver<bool>,
}

impl LaunchTicket {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    pub fn cancelled_flag(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }

    /// Run `operation` until completion or cancellation of this launch ticket.
    pub async fn run<T>(&mut self, operation: impl Future<Output = T>) -> Result<T, String> {
        wait_for_launch(&mut self.receiver, operation).await
    }
}

struct ActiveLaunch {
    cancelled: Arc<AtomicBool>,
    sender: watch::Sender<bool>,
    session: Option<String>,
    claimed: bool,
}

/// Coordinates exclusive launch admission, cancellation, and handoff to a running game session.
#[derive(Default)]
pub struct LaunchController {
    active: Option<ActiveLaunch>,
}

impl LaunchController {
    pub fn begin(&mut self) -> Result<LaunchTicket, String> {
        if self.active.is_some() {
            return Err("A game is already launching".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = watch::channel(false);
        self.active = Some(ActiveLaunch {
            cancelled: cancelled.clone(),
            sender,
            session: None,
            claimed: false,
        });
        Ok(LaunchTicket {
            cancelled,
            receiver,
        })
    }

    pub fn claim(&mut self) -> Result<LaunchTicket, String> {
        let active = self
            .active
            .as_mut()
            .ok_or_else(|| "No launch has been prepared".to_string())?;
        if active.claimed || active.session.is_some() {
            return Err("A game is already launching".into());
        }
        active.claimed = true;
        Ok(LaunchTicket {
            cancelled: active.cancelled.clone(),
            receiver: active.sender.subscribe(),
        })
    }

    pub fn cancel(&mut self) -> Result<Option<String>, String> {
        let Some(active) = self.active.as_mut() else {
            return Err("No game launch is active".into());
        };
        active.cancelled.store(true, Ordering::Release);
        let _ = active.sender.send(true);
        let session = active.session.clone();
        if session.is_none() {
            self.active = None;
        }
        Ok(session)
    }

    pub fn clear_pending(&mut self, ticket: &LaunchTicket) {
        if self.active.as_ref().is_some_and(|active| {
            active.session.is_none() && Arc::ptr_eq(&active.cancelled, &ticket.cancelled)
        }) {
            self.active = None;
        }
    }

    pub fn attach_session(&mut self, ticket: &LaunchTicket, id: String) -> bool {
        let Some(active) = self.active.as_mut() else {
            return false;
        };
        if !Arc::ptr_eq(&active.cancelled, &ticket.cancelled)
            || active.cancelled.load(Ordering::Acquire)
        {
            return false;
        }
        active.session = Some(id);
        true
    }

    pub fn finish_session(&mut self, id: &str) {
        if self
            .active
            .as_ref()
            .and_then(|active| active.session.as_deref())
            == Some(id)
        {
            self.active = None;
        }
    }
}

/// Race an async operation against a launch cancellation channel.
pub async fn wait_for_launch<T>(
    cancelled: &mut watch::Receiver<bool>,
    operation: impl Future<Output = T>,
) -> Result<T, String> {
    if *cancelled.borrow() {
        return Err(LAUNCH_CANCELLED.into());
    }
    tokio::select! {
        value = operation => Ok(value),
        changed = cancelled.changed() => match changed {
            Ok(()) if *cancelled.borrow() => Err(LAUNCH_CANCELLED.into()),
            Ok(()) => Err(LAUNCH_CANCELLED.into()),
            Err(_) => Err(LAUNCH_CANCELLED.into()),
        },
    }
}

/// Choose the server address to auto-join: explicit world suppresses server auto-join;
/// otherwise prefer an explicit override over the instance's configured default.
pub fn select_server(
    world: bool,
    explicit: Option<String>,
    configured: Option<String>,
) -> Option<String> {
    if world {
        return None;
    }
    explicit
        .filter(|address| !address.trim().is_empty())
        .or(configured)
}

/// Prepare `authlib-injector` for third-party Authlib / Yggdrasil Connect accounts.
pub async fn prepare_authlib(
    option: LaunchOption,
    download_manager: &DownloadManager,
    authlib_jar_path: &Path,
) -> Result<LaunchOption, String> {
    let profile = option.account().clone();
    if !matches!(
        profile.profile_type,
        ProfileType::Authlib | ProfileType::YggdrasilConnect
    ) {
        return Ok(option);
    }
    let agent = authlib::prepare(download_manager, &profile, authlib_jar_path).await?;
    Ok(option.with_authlib(agent))
}

/// Prepare the local loopback skin server + `authlib-injector` when launching an offline
/// profile with a custom skin.
pub async fn prepare_offline_skin(
    mut option: LaunchOption,
    download_manager: &DownloadManager,
    authlib_jar_path: &Path,
) -> Result<(LaunchOption, Option<SkinServer>), String> {
    if option.account().profile_type != ProfileType::Offline
        || option.account().offline_skin.is_none()
    {
        return Ok((option, None));
    }
    let jar = authlib::ensure_jar(download_manager, authlib_jar_path).await?;
    let server = offline_skin::start(option.account()).await?;
    option = option.with_authlib(AuthlibAgent {
        jar,
        server: server.url.clone(),
        prefetched: server.metadata.clone(),
    });
    Ok((option, Some(server)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_target_prefers_world_then_explicit_server() {
        let configured = Some("configured.example".to_owned());
        let explicit = Some("chosen.example".to_owned());
        assert_eq!(
            select_server(false, explicit.clone(), configured.clone()),
            explicit
        );
        assert_eq!(select_server(false, None, configured.clone()), configured);
        assert_eq!(select_server(true, explicit, configured), None);
    }

    #[test]
    fn cancelling_a_pending_launch_releases_the_controller() {
        let mut controller = LaunchController::default();
        let ticket = controller.begin().unwrap();
        assert!(controller.begin().is_err());

        assert_eq!(controller.cancel().unwrap(), None);
        assert!(ticket.is_cancelled());
        assert!(controller.active.is_none());
        assert!(!controller.attach_session(&ticket, "late-session".into()));
    }

    #[test]
    fn cancelling_a_started_launch_waits_for_session_shutdown() {
        let mut controller = LaunchController::default();
        let ticket = controller.begin().unwrap();
        controller.claim().unwrap();
        assert!(controller.attach_session(&ticket, "session".into()));

        assert_eq!(controller.cancel().unwrap(), Some("session".into()));
        assert!(controller.active.is_some());
        controller.finish_session("session");
        assert!(controller.active.is_none());
    }

    #[tokio::test]
    async fn cancelled_ticket_does_not_start_future_work() {
        let mut controller = LaunchController::default();
        let mut ticket = controller.begin().unwrap();
        controller.cancel().unwrap();

        let result = ticket.run(async { "started" }).await;
        assert_eq!(result.unwrap_err(), LAUNCH_CANCELLED);
    }
}
