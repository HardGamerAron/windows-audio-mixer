//! A Windows hangerőkeverő elérése (Core Audio): fő hangerő, mikrofon és alkalmazásonkénti munkamenetek.
use windows::core::{Interface, Result, PWSTR};
use windows::Win32::Foundation::{CloseHandle, S_OK};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;

enum Control {
    Device(IAudioEndpointVolume),
    App(ISimpleAudioVolume),
}

pub struct Strip {
    pub name: String,
    control: Control,
    meter: IAudioMeterInformation,
}

impl Strip {
    /// Hangerő (0..1) és némítás a Windows aktuális állapota szerint.
    pub fn read(&self) -> Result<(f32, bool)> {
        unsafe {
            Ok(match &self.control {
                Control::Device(v) => (v.GetMasterVolumeLevelScalar()?, v.GetMute()?.as_bool()),
                Control::App(v) => (v.GetMasterVolume()?, v.GetMute()?.as_bool()),
            })
        }
    }
    pub fn set_volume(&self, x: f32) -> Result<()> {
        unsafe {
            match &self.control {
                Control::Device(v) => v.SetMasterVolumeLevelScalar(x, std::ptr::null()),
                Control::App(v) => v.SetMasterVolume(x, std::ptr::null()),
            }
        }
    }
    pub fn set_mute(&self, m: bool) -> Result<()> {
        unsafe {
            match &self.control {
                Control::Device(v) => v.SetMute(m, std::ptr::null()),
                Control::App(v) => v.SetMute(m, std::ptr::null()),
            }
        }
    }
    pub fn peak(&self) -> f32 {
        unsafe { self.meter.GetPeakValue().unwrap_or(0.0) }
    }
}

fn process_name(pid: u32) -> String {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                return path.rsplit('\\').next().unwrap_or(&path).trim_end_matches(".exe").to_string();
            }
        }
    }
    format!("PID {pid}")
}

fn device(e: &IMMDeviceEnumerator, flow: EDataFlow, name: &str) -> Result<Strip> {
    unsafe {
        let d = e.GetDefaultAudioEndpoint(flow, eMultimedia)?;
        Ok(Strip {
            name: name.into(),
            control: Control::Device(d.Activate(CLSCTX_ALL, None)?),
            meter: d.Activate(CLSCTX_ALL, None)?,
        })
    }
}

pub fn list() -> Result<Vec<Strip>> {
    unsafe {
        // Ha a szál COM-ja már inicializálva van, a hibakód ártalmatlan.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let mut strips = vec![device(&e, eRender, "FŐ HANGERŐ")?];
        if let Ok(mic) = device(&e, eCapture, "MIKROFON") {
            strips.push(mic);
        }
        let manager: IAudioSessionManager2 = e.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let control: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
            if control.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let name = if control.IsSystemSoundsSession() == S_OK {
                "Rendszerhangok".to_string()
            } else {
                process_name(control.GetProcessId().unwrap_or(0))
            };
            strips.push(Strip { name, control: Control::App(control.cast()?), meter: control.cast()? });
        }
        Ok(strips)
    }
}
