//! Linux / cross-platform `hidapi` implementation of [`Transport`].

use hidapi::{HidApi, HidDevice};

use crate::protocol::{ProtocolError, Transport, REPORT_SIZE};
use crate::{ConnectionKind, PID_WIRED, PID_WIRELESS, VID};

pub struct HidapiTransport {
    device: HidDevice,
    pub connection: ConnectionKind,
}

impl HidapiTransport {
    pub fn list_interfaces() -> Result<Vec<(String, u16, u16, u16)>, ProtocolError> {
        let api = HidApi::new().map_err(|e| ProtocolError::Io(e.to_string()))?;
        let mut out = Vec::new();
        for info in api.device_list() {
            if info.vendor_id() == VID
                && (info.product_id() == PID_WIRED || info.product_id() == PID_WIRELESS)
            {
                out.push((
                    info.path().to_string_lossy().into_owned(),
                    info.product_id(),
                    info.usage_page(),
                    info.usage(),
                ));
            }
        }
        Ok(out)
    }

    pub fn open_first() -> Result<Self, ProtocolError> {
        let api = HidApi::new().map_err(|e| ProtocolError::Io(e.to_string()))?;
        let mut candidates = Vec::new();
        for info in api.device_list() {
            if info.vendor_id() == VID
                && (info.product_id() == PID_WIRED || info.product_id() == PID_WIRELESS)
            {
                candidates.push(info.clone());
            }
        }
        let chosen = candidates
            .iter()
            .find(|d| d.usage_page() >= 0xff00)
            .or_else(|| candidates.last())
            .ok_or_else(|| {
                ProtocolError::Io("Basike BA-KEY391 (258a:019d / 258a:0150) not found".to_string())
            })?;

        let connection = ConnectionKind::from_pid(chosen.product_id()).unwrap();
        let device = chosen
            .open_device(&api)
            .map_err(|e| ProtocolError::Io(e.to_string()))?;
        Ok(Self { device, connection })
    }
}

impl Transport for HidapiTransport {
    fn send_feature_report(&mut self, data: &[u8; REPORT_SIZE]) -> Result<(), ProtocolError> {
        self.device
            .send_feature_report(data)
            .map_err(|e| ProtocolError::Io(e.to_string()))
    }

    fn get_feature_report(&mut self, buf: &mut [u8; REPORT_SIZE]) -> Result<usize, ProtocolError> {
        self.device
            .get_feature_report(buf)
            .map_err(|e| ProtocolError::Io(e.to_string()))
    }
}
