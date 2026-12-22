//! Autostart from inside a Flatpak sandbox, through the Background portal.
//!
//! A sandboxed agent cannot use the mechanisms in [`super::linux`]: its
//! `$XDG_CONFIG_HOME` and `$XDG_DATA_HOME` are private to the app, and there is
//! no `systemctl` to call. The portal writes the login entry on the host
//! instead, as `~/.config/autostart/<app id>.desktop`, and wraps the command
//! line in the `flatpak run` that starts it. It owns that file, and removes it
//! when asked for no autostart.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::thread;

use tracing::{info, warn};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const REQUEST_TOKEN: &str = "openlogi_autostart";

/// The value the most recent [`reconcile`] asked for.
static WANTED: Mutex<bool> = Mutex::new(false);

/// Whether this process runs inside a Flatpak sandbox.
pub(super) fn is_sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Ask the portal to match `enabled`, without waiting for the answer.
///
/// The portal may put the question to the user, so the request runs on its own
/// thread. Requests run one at a time and each applies the newest value, so the
/// last toggle wins whatever order the threads run in.
pub(super) fn reconcile(enabled: bool) {
    static REQUEST: Mutex<()> = Mutex::new(());

    *WANTED.lock().unwrap_or_else(PoisonError::into_inner) = enabled;
    let spawned = thread::Builder::new()
        .name("openlogi-autostart-portal".into())
        .spawn(|| {
            let _one_at_a_time = REQUEST.lock().unwrap_or_else(PoisonError::into_inner);
            let wanted = *WANTED.lock().unwrap_or_else(PoisonError::into_inner);
            match request(wanted) {
                Ok(granted) if granted == wanted => {
                    info!(enabled = wanted, "portal reconciled agent autostart");
                }
                Ok(granted) => warn!(
                    wanted,
                    granted, "the desktop did not allow starting the agent at login"
                ),
                Err(error) => warn!(%error, wanted, "autostart portal request failed"),
            }
        });
    if let Err(error) = spawned {
        warn!(%error, "could not start the autostart portal request");
    }
}

/// Make the request and return whether autostart is on afterwards.
fn request(enabled: bool) -> zbus::Result<bool> {
    let connection = Connection::session()?;
    let portal = Proxy::new(
        &connection,
        PORTAL,
        PORTAL_PATH,
        "org.freedesktop.portal.Background",
    )?;
    // Subscribed before the call, on the path the portal derives from our bus
    // name and token, so an immediate answer cannot be missed.
    let sender = connection
        .unique_name()
        .ok_or_else(|| zbus::Error::Failure("no unique bus name".into()))?;
    let answer = Proxy::new(
        &connection,
        PORTAL,
        request_path(sender.as_str()),
        "org.freedesktop.portal.Request",
    )?;
    let mut responses = answer.receive_signal("Response")?;

    let options = HashMap::from([
        ("handle_token", Value::from(REQUEST_TOKEN)),
        ("autostart", Value::from(enabled)),
        ("commandline", Value::from(vec!["openlogi-agent"])),
    ]);
    let _: OwnedObjectPath = portal.call("RequestBackground", &("", options))?;

    let response = responses
        .next()
        .ok_or_else(|| zbus::Error::Failure("the portal closed without answering".into()))?;
    let (_, results): (u32, HashMap<String, OwnedValue>) = response.body().deserialize()?;
    Ok(results
        .get("autostart")
        .and_then(|value| bool::try_from(value).ok())
        .unwrap_or(false))
}

/// Where the portal publishes the request made by bus name `sender`.
fn request_path(sender: &str) -> String {
    let sender = sender.trim_start_matches(':').replace('.', "_");
    format!("{PORTAL_PATH}/request/{sender}/{REQUEST_TOKEN}")
}

#[cfg(test)]
mod tests {
    use super::request_path;

    #[test]
    fn the_request_path_follows_the_portal_convention() {
        assert_eq!(
            request_path(":1.42"),
            "/org/freedesktop/portal/desktop/request/1_42/openlogi_autostart"
        );
    }
}
