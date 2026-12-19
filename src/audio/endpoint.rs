//! WASAPI device events. The loader registers and unregisters on its own
//! COM apartment. Notifications can arrive on other threads or after a skip.
use super::transport::Transport;
use rodio::cpal::{Device, traits::DeviceTrait};
use std::{
    cell::RefCell,
    sync::{Arc, Weak},
};
use windows::Win32::{
    Foundation::PROPERTYKEY,
    Media::Audio::{
        DEVICE_STATE, DEVICE_STATE_ACTIVE, EDataFlow, ERole, IMMDeviceEnumerator,
        IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eRender,
    },
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
};
use windows_core::{PCWSTR, Result, implement};

#[implement(IMMNotificationClient)]
struct Listener {
    id: Vec<u16>,
    follows_default: bool,
    control: Weak<Transport>,
}

impl Listener {
    fn matches(&self, id: &PCWSTR) -> bool {
        // MMDevice owns the null-terminated endpoint ID for this callback.
        !id.is_null() && unsafe { id.as_wide() } == self.id
    }

    fn disconnect(&self) {
        if let Some(control) = self.control.upgrade() {
            control.disconnect();
        }
    }
}

impl IMMNotificationClient_Impl for Listener_Impl {
    fn OnDeviceStateChanged(&self, id: &PCWSTR, state: DEVICE_STATE) -> Result<()> {
        if state != DEVICE_STATE_ACTIVE && self.matches(id) {
            self.disconnect();
        }
        Ok(())
    }

    fn OnDeviceRemoved(&self, id: &PCWSTR) -> Result<()> {
        if self.matches(id) {
            self.disconnect();
        }
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, id: &PCWSTR) -> Result<()> {
        // CPAL selects eConsole. A microphone or communications change is unrelated.
        if self.follows_default && flow == eRender && role == eConsole && !self.matches(id) {
            self.disconnect();
        }
        Ok(())
    }

    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

struct Registration {
    devices: IMMDeviceEnumerator,
    listener: IMMNotificationClient,
}

impl Registration {
    fn new(listener: Listener) -> Result<Self> {
        let listener: IMMNotificationClient = listener.into();
        // WASAPI has initialized COM on this thread during device selection.
        unsafe {
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            devices.RegisterEndpointNotificationCallback(&listener)?;
            Ok(Self { devices, listener })
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        // Keep the client alive until unregister returns.
        unsafe {
            let _ = self
                .devices
                .UnregisterEndpointNotificationCallback(&self.listener);
        }
    }
}

thread_local! {
    static SUBSCRIPTION: RefCell<Option<Registration>> = const { RefCell::new(None) };
}

#[cfg(test)]
pub(super) fn simulate_route_change() -> Result<()> {
    SUBSCRIPTION.with_borrow(|entry| unsafe {
        entry
            .as_ref()
            .expect("registered WASAPI callback")
            .listener
            .OnDefaultDeviceChanged(eRender, eConsole, PCWSTR::null())
    })
}

pub(super) fn watch(device: &Device, follows_default: bool, control: &Arc<Transport>) {
    // Device errors and the progress watchdog also work without notifications.
    let registration = device.id().ok().and_then(|id| {
        Registration::new(Listener {
            id: id.1.encode_utf16().collect(),
            follows_default,
            control: Arc::downgrade(control),
        })
        .ok()
    });
    SUBSCRIPTION.with(|slot| slot.replace(registration));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Media::Audio::{DEVICE_STATE_UNPLUGGED, eCapture, eCommunications};
    use windows_core::w;

    fn listen(follows_default: bool) -> (Arc<Transport>, IMMNotificationClient) {
        let control = Arc::new(Transport::new(0., 0.));
        let listener = Listener {
            id: "phones".encode_utf16().collect(),
            follows_default,
            control: Arc::downgrade(&control),
        };
        (control, listener.into())
    }

    #[test]
    fn unplug_only_stops_the_selected_endpoint() -> Result<()> {
        let (control, client) = listen(false);
        unsafe {
            client.OnDeviceRemoved(w!("other"))?;
            client.OnDeviceStateChanged(w!("phones"), DEVICE_STATE_ACTIVE)?;
            client.OnDefaultDeviceChanged(eRender, eConsole, w!("speakers"))?;
            assert!(!control.disconnected());
            client.OnDeviceStateChanged(w!("phones"), DEVICE_STATE_UNPLUGGED)?;
            assert!(control.disconnected());
            // A later arrival must never resume automatically.
            client.OnDeviceAdded(w!("phones"))?;
            assert!(control.disconnected());
        }
        Ok(())
    }

    #[test]
    fn default_output_change_ignores_microphones_and_unchanged_ids() -> Result<()> {
        let (control, client) = listen(true);
        unsafe {
            client.OnDefaultDeviceChanged(eCapture, eConsole, w!("microphone"))?;
            client.OnDefaultDeviceChanged(eRender, eCommunications, w!("headset"))?;
            client.OnDefaultDeviceChanged(eRender, eConsole, w!("phones"))?;
            assert!(!control.disconnected());
            client.OnDefaultDeviceChanged(eRender, eConsole, PCWSTR::null())?;
            assert!(control.disconnected());
        }
        Ok(())
    }
}
