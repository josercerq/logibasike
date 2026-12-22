//! The Basike BA-KEY391 keyboard, driven for [`Agent::basike`].
//!
//! It speaks its own protocol, so it sits outside the HID++ inventory and its
//! sessions: each command opens the keyboard, runs, and closes it.
//!
//! [`Agent::basike`]: openlogi_ipc::Agent::basike

use std::sync::{Mutex, PoisonError};

use logibasike_basike::hid_transport::HidapiTransport;
use logibasike_basike::{BasikeKeyboard, ProtocolError, Transport};
use openlogi_ipc::{BasikeClock, BasikeCommand, BasikeError, KeyboardLink};

/// Run `command` off the async runtime, one at a time: the keyboard cannot
/// tell the packets of two interleaved writes apart.
pub(crate) async fn run(command: BasikeCommand) -> Result<KeyboardLink, BasikeError> {
    static KEYBOARD: Mutex<()> = Mutex::new(());

    tokio::task::spawn_blocking(move || {
        let _one_at_a_time = KEYBOARD.lock().unwrap_or_else(PoisonError::into_inner);
        let transport = HidapiTransport::open_first().map_err(to_wire)?;
        let link = transport.connection;
        apply(&mut BasikeKeyboard::new(transport, link), command)?;
        Ok(link)
    })
    .await
    .unwrap_or_else(|error| Err(BasikeError::Failed(error.to_string())))
}

fn apply<T: Transport>(
    keyboard: &mut BasikeKeyboard<T>,
    command: BasikeCommand,
) -> Result<(), BasikeError> {
    match command {
        BasikeCommand::Detect => Ok(()),
        BasikeCommand::SetLighting(led) => keyboard.set_led(&led),
        BasikeCommand::ShowColor(color) => keyboard.set_live_solid_color(color),
        BasikeCommand::SetKeymap(slots) => {
            let slots = slots.as_slice().try_into().map_err(|_| {
                BasikeError::Failed(format!(
                    "o mapa de teclas tem {} bytes em vez de 512",
                    slots.len()
                ))
            })?;
            keyboard.set_keymap(slots)
        }
        BasikeCommand::SetMacro { name, events } => keyboard.set_macro(&name, &events),
        BasikeCommand::SetClock(BasikeClock {
            year,
            month,
            day,
            hour,
            minute,
            second,
            weekday,
        }) => keyboard.sync_screen_clock(year, month, day, hour, minute, second, weekday),
        BasikeCommand::UploadScreen(frame) => keyboard.send_screen_frame(&frame),
    }
    .map_err(to_wire)
}

fn to_wire(error: ProtocolError) -> BasikeError {
    match error {
        ProtocolError::WiredRequired => BasikeError::WiredRequired,
        other => BasikeError::Failed(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use logibasike_basike::{REPORT_SIZE, Rgb};

    use super::*;

    /// Accepts every packet and answers nothing.
    struct Accepting;

    impl Transport for Accepting {
        fn send_feature_report(&mut self, _: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError> {
            Ok(())
        }

        fn get_feature_report(
            &mut self,
            _: &mut [u8; REPORT_SIZE],
        ) -> Result<usize, ProtocolError> {
            Ok(0)
        }

        fn read_input(&mut self, _: &mut [u8], _: Duration) -> Result<usize, ProtocolError> {
            Ok(0)
        }
    }

    fn keyboard(link: KeyboardLink) -> BasikeKeyboard<Accepting> {
        BasikeKeyboard::new(Accepting, link)
    }

    #[test]
    fn a_setting_through_the_receiver_asks_for_the_cable() {
        let color = BasikeCommand::ShowColor(Rgb { r: 1, g: 2, b: 3 });
        assert_eq!(
            apply(&mut keyboard(KeyboardLink::Wireless24G), color.clone()),
            Err(BasikeError::WiredRequired)
        );
        assert_eq!(apply(&mut keyboard(KeyboardLink::Wired), color), Ok(()));
    }

    #[test]
    fn detecting_works_through_the_receiver() {
        assert_eq!(
            apply(
                &mut keyboard(KeyboardLink::Wireless24G),
                BasikeCommand::Detect
            ),
            Ok(())
        );
    }

    #[test]
    fn a_key_map_or_frame_of_the_wrong_size_is_refused() {
        for command in [
            BasikeCommand::SetKeymap(vec![0; 511]),
            BasikeCommand::UploadScreen(vec![0; 10]),
        ] {
            assert!(matches!(
                apply(&mut keyboard(KeyboardLink::Wired), command),
                Err(BasikeError::Failed(_))
            ));
        }
    }
}
