use crate::dsp::StereoRingBuffer;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct RunningApp {
    pub pid: u32,
    pub exe_name: String, // lowercase, e.g. "brave.exe"
    pub display_name: String,
    pub window_title: String,
}

#[cfg(target_os = "windows")]
mod imp {
    // Win32 FFI mirrors the Windows API naming (HWND, GUID, WNDCLASSEXW, ...);
    // the capitalized acronym names are intentional.
    #![allow(clippy::upper_case_acronyms)]

    use super::{Arc, RunningApp, StereoRingBuffer};
    use std::collections::HashSet;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr;
    use std::sync::atomic::{fence, AtomicBool, AtomicU32, Ordering};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;

    type HWND = *mut c_void;
    type HANDLE = *mut c_void;
    type BOOL = i32;
    type DWORD = u32;
    type LPARAM = isize;
    type HRESULT = i32;

    const S_OK: HRESULT = 0;
    const E_NOINTERFACE: HRESULT = 0x8000_4002u32 as i32;
    const COINIT_MULTITHREADED: DWORD = 0;
    const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;
    const WAIT_OBJECT_0: DWORD = 0;
    const VT_BLOB: u16 = 65;

    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;
    const AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM: u32 = 0x8000_0000;
    const AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY: u32 = 0x0800_0000;
    const AUDCLNT_BUFFERFLAGS_SILENT: u32 = 0x2;
    const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;

    const AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK: u32 = 1;
    const PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE: u32 = 0;

    const SW_SHOWNORMAL: i32 = 1;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_IUNKNOWN: GUID = GUID {
        data1: 0x0000_0000,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    const IID_IAGILE_OBJECT: GUID = GUID {
        data1: 0x94ea_2b94,
        data2: 0xe9cc,
        data3: 0x49e0,
        data4: [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
    };

    const IID_COMPLETION_HANDLER: GUID = GUID {
        data1: 0x41d9_49ab,
        data2: 0x9862,
        data3: 0x444a,
        data4: [0x80, 0xf6, 0xc2, 0x61, 0x33, 0x4d, 0xa5, 0xeb],
    };

    const IID_IAUDIO_CLIENT: GUID = GUID {
        data1: 0x1cb9_ad4c,
        data2: 0xdbfa,
        data3: 0x4c32,
        data4: [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
    };

    const IID_IAUDIO_CAPTURE_CLIENT: GUID = GUID {
        data1: 0xc8ad_bd64,
        data2: 0xe71e,
        data3: 0x48a0,
        data4: [0xa4, 0xde, 0x18, 0x5c, 0x39, 0x5c, 0xd3, 0x17],
    };

    #[repr(C)]
    struct PropVariantBlob {
        vt: u16,
        reserved1: u16,
        reserved2: u16,
        reserved3: u16,
        cb_size: u32,
        #[cfg(target_pointer_width = "64")]
        _pad: u32,
        p_blob_data: *mut u8,
    }

    #[repr(C)]
    struct AudioClientActivationParams {
        activation_type: u32,
        target_process_id: u32,
        process_loopback_mode: u32,
    }

    #[repr(C)]
    struct WAVEFORMATEX {
        w_format_tag: u16,
        n_channels: u16,
        n_samples_per_sec: u32,
        n_avg_bytes_per_sec: u32,
        n_block_align: u16,
        w_bits_per_sample: u16,
        cb_size: u16,
    }

    #[repr(C)]
    struct UnknownVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    #[repr(C)]
    struct HandlerVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        activate_completed: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    }

    #[repr(C)]
    struct AsyncOpVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_activate_result: unsafe extern "system" fn(*mut c_void, *mut HRESULT, *mut *mut c_void) -> HRESULT,
    }

    #[repr(C)]
    struct AudioClientVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        initialize: unsafe extern "system" fn(*mut c_void, u32, u32, i64, i64, *const WAVEFORMATEX, *const GUID) -> HRESULT,
        get_buffer_size: *const c_void,
        get_stream_latency: *const c_void,
        get_current_padding: *const c_void,
        is_format_supported: *const c_void,
        get_mix_format: *const c_void,
        get_device_period: *const c_void,
        start: unsafe extern "system" fn(*mut c_void) -> HRESULT,
        stop: unsafe extern "system" fn(*mut c_void) -> HRESULT,
        reset: *const c_void,
        set_event_handle: *const c_void,
        get_service: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    }

    #[repr(C)]
    struct AudioCaptureClientVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_buffer: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32, *mut u64, *mut u64) -> HRESULT,
        release_buffer: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
        get_next_packet_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    }

    #[repr(C)]
    struct CompletionHandler {
        vtbl: *const HandlerVtbl,
        ref_count: AtomicU32,
        event: HANDLE,
    }

    unsafe extern "system" fn handler_qi(
        this: *mut c_void,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        if riid.is_null() || ppv.is_null() {
            return E_NOINTERFACE;
        }
        let id = *riid;
        if id == IID_IUNKNOWN || id == IID_IAGILE_OBJECT || id == IID_COMPLETION_HANDLER {
            handler_add_ref(this);
            *ppv = this;
            S_OK
        } else {
            *ppv = ptr::null_mut();
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn handler_add_ref(this: *mut c_void) -> u32 {
        let h = &*(this as *const CompletionHandler);
        h.ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn handler_release(this: *mut c_void) -> u32 {
        let h = &*(this as *const CompletionHandler);
        let prev = h.ref_count.fetch_sub(1, Ordering::Release);
        if prev == 1 {
            fence(Ordering::Acquire);
            let boxed = Box::from_raw(this as *mut CompletionHandler);
            if !boxed.event.is_null() {
                CloseHandle(boxed.event);
            }
            drop(boxed);
        }
        prev.saturating_sub(1)
    }

    unsafe extern "system" fn handler_activate_completed(
        this: *mut c_void,
        _op: *mut c_void,
    ) -> HRESULT {
        let h = &*(this as *const CompletionHandler);
        if !h.event.is_null() {
            SetEvent(h.event);
        }
        S_OK
    }

    static HANDLER_VTBL: HandlerVtbl = HandlerVtbl {
        query_interface: handler_qi,
        add_ref: handler_add_ref,
        release: handler_release,
        activate_completed: handler_activate_completed,
    };

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcessId() -> DWORD;
        fn OpenProcess(dw_desired_access: DWORD, b_inherit_handle: BOOL, dw_process_id: DWORD) -> HANDLE;
        fn QueryFullProcessImageNameW(
            h_process: HANDLE,
            dw_flags: DWORD,
            lp_exe_name: *mut u16,
            lpdw_size: *mut DWORD,
        ) -> BOOL;
        fn CloseHandle(h_object: HANDLE) -> BOOL;
        fn CreateEventW(
            lp_event_attributes: *const c_void,
            b_manual_reset: BOOL,
            b_initial_state: BOOL,
            lp_name: *const u16,
        ) -> HANDLE;
        fn SetEvent(h_event: HANDLE) -> BOOL;
        fn WaitForSingleObject(h_handle: HANDLE, dw_milliseconds: DWORD) -> DWORD;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(
            lp_enum_func: Option<unsafe extern "system" fn(HWND, LPARAM) -> BOOL>,
            l_param: LPARAM,
        ) -> BOOL;
        fn IsWindowVisible(h_wnd: HWND) -> BOOL;
        fn GetWindowTextW(h_wnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
        fn GetWindowThreadProcessId(h_wnd: HWND, lpdw_process_id: *mut DWORD) -> DWORD;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: HWND,
            lp_operation: *const u16,
            lp_file: *const u16,
            lp_parameters: *const u16,
            lp_directory: *const u16,
            n_show_cmd: i32,
        ) -> isize;
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: DWORD) -> HRESULT;
        fn CoUninitialize();
    }

    #[link(name = "mmdevapi")]
    extern "system" {
        fn ActivateAudioInterfaceAsync(
            device_interface_path: *const u16,
            riid: *const GUID,
            activation_params: *const PropVariantBlob,
            completion_handler: *mut c_void,
            activation_operation: *mut *mut c_void,
        ) -> HRESULT;
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn friendly_name_from_exe(exe_lower: &str) -> String {
        match exe_lower {
            "brave.exe" => "Brave Browser".to_string(),
            "chrome.exe" => "Google Chrome".to_string(),
            "msedge.exe" => "Microsoft Edge".to_string(),
            "firefox.exe" => "Firefox".to_string(),
            "opera.exe" => "Opera".to_string(),
            "discord.exe" => "Discord".to_string(),
            "spotify.exe" => "Spotify".to_string(),
            "steam.exe" => "Steam".to_string(),
            "obs64.exe" => "OBS Studio".to_string(),
            "vlc.exe" => "VLC Media Player".to_string(),
            "teams.exe" | "ms-teams.exe" => "Microsoft Teams".to_string(),
            "zoom.exe" => "Zoom".to_string(),
            "slack.exe" => "Slack".to_string(),
            "telegram.exe" => "Telegram".to_string(),
            other => {
                let stem = other.strip_suffix(".exe").unwrap_or(other);
                let mut chars = stem.chars();
                match chars.next() {
                    Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                    None => other.to_string(),
                }
            }
        }
    }

    fn is_ignored_shell_exe(exe_lower: &str) -> bool {
        matches!(
            exe_lower,
            "applicationframehost.exe"
                | "searchhost.exe"
                | "shellexperiencehost.exe"
                | "startmenuexperiencehost.exe"
                | "textinputhost.exe"
                | "lockapp.exe"
                | "systemsettings.exe"
        )
    }

    unsafe fn process_exe_name(pid: DWORD) -> Option<String> {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as DWORD;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
        CloseHandle(h);
        if ok == 0 || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        let name = full.rsplit('\\').next().unwrap_or(&full);
        if name.is_empty() {
            None
        } else {
            Some(name.to_lowercase())
        }
    }

    struct EnumState {
        self_pid: DWORD,
        seen: HashSet<String>,
        apps: Vec<RunningApp>,
    }

    unsafe extern "system" fn enum_apps_cb(hwnd: HWND, l_param: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut title_buf = [0u16; 256];
        let t_len = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
        if t_len <= 0 {
            return 1;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let state = &mut *(l_param as *mut EnumState);
        if pid == 0 || pid == state.self_pid {
            return 1;
        }
        let Some(exe) = process_exe_name(pid) else {
            return 1;
        };
        if is_ignored_shell_exe(&exe) || state.seen.contains(&exe) {
            return 1;
        }
        let title = String::from_utf16_lossy(&title_buf[..t_len as usize]);
        let display_name = friendly_name_from_exe(&exe);
        state.seen.insert(exe.clone());
        state.apps.push(RunningApp {
            pid,
            exe_name: exe,
            display_name,
            window_title: title,
        });
        1
    }

    pub fn list_running_apps() -> Vec<RunningApp> {
        let mut state = EnumState {
            self_pid: unsafe { GetCurrentProcessId() },
            seen: HashSet::new(),
            apps: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(enum_apps_cb), &mut state as *mut EnumState as LPARAM);
        }
        state
            .apps
            .sort_by_key(|a| a.display_name.to_lowercase());
        state.apps
    }

    pub fn find_pids_for_exes(exes: &[String]) -> Vec<(String, u32)> {
        if exes.is_empty() {
            return Vec::new();
        }
        let wanted: HashSet<String> = exes.iter().map(|s| s.to_lowercase()).collect();
        list_running_apps()
            .into_iter()
            .filter(|a| wanted.contains(&a.exe_name))
            .map(|a| (a.exe_name, a.pid))
            .collect()
    }

    pub fn open_windows_app_audio_settings() {
        let op = to_wide_null("open");
        let target = to_wide_null("ms-settings:apps-volume");
        unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                op.as_ptr(),
                target.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    pub fn open_sound_control_panel() {
        let op = to_wide_null("open");
        let file = to_wide_null("control.exe");
        let params = to_wide_null("mmsys.cpl,,0");
        unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }

    unsafe fn com_release(obj: *mut c_void) {
        if !obj.is_null() {
            let vtbl = *(obj as *mut *const UnknownVtbl);
            ((*vtbl).release)(obj);
        }
    }

    pub struct AppLoopbackHandle {
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    }

    impl AppLoopbackHandle {
        pub fn spawn(pid: u32, sample_rate: u32, ring: Arc<StereoRingBuffer>) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let stop_bg = stop.clone();
            let join = thread::Builder::new()
                .name(format!("app-loop-{pid}"))
                .spawn(move || unsafe {
                    run_process_loopback(pid, sample_rate.max(8_000), ring, stop_bg);
                })
                .ok();
            Self { stop, join }
        }

        pub fn stop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }

    impl Drop for AppLoopbackHandle {
        fn drop(&mut self) {
            self.stop();
        }
    }

    unsafe fn run_process_loopback(
        pid: u32,
        sample_rate: u32,
        ring: Arc<StereoRingBuffer>,
        stop: Arc<AtomicBool>,
    ) {
        let hr_co = CoInitializeEx(ptr::null_mut(), COINIT_MULTITHREADED);
        let did_co_init = hr_co >= 0;

        let event = CreateEventW(ptr::null(), 0, 0, ptr::null());
        if event.is_null() {
            if did_co_init {
                CoUninitialize();
            }
            return;
        }

        let handler = Box::into_raw(Box::new(CompletionHandler {
            vtbl: &HANDLER_VTBL,
            ref_count: AtomicU32::new(1),
            event,
        }));

        let mut act_params = AudioClientActivationParams {
            activation_type: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            target_process_id: pid,
            process_loopback_mode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
        };
        let prop = PropVariantBlob {
            vt: VT_BLOB,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            cb_size: size_of::<AudioClientActivationParams>() as u32,
            #[cfg(target_pointer_width = "64")]
            _pad: 0,
            p_blob_data: &mut act_params as *mut AudioClientActivationParams as *mut u8,
        };

        let dev_id = to_wide_null("VAD\\Process_Loopback");
        let mut async_op: *mut c_void = ptr::null_mut();
        let hr_act = ActivateAudioInterfaceAsync(
            dev_id.as_ptr(),
            &IID_IAUDIO_CLIENT,
            &prop,
            handler as *mut c_void,
            &mut async_op,
        );

        let mut client_ptr: *mut c_void = ptr::null_mut();
        if hr_act >= 0 && !async_op.is_null() {
            let waited = WaitForSingleObject(event, 3000);
            if waited == WAIT_OBJECT_0 {
                let op_vtbl = *(async_op as *mut *const AsyncOpVtbl);
                let mut res_hr: HRESULT = -1;
                if ((*op_vtbl).get_activate_result)(async_op, &mut res_hr, &mut client_ptr) >= 0
                    && res_hr >= 0
                    && !client_ptr.is_null()
                {
                    // Activated successfully.
                } else {
                    client_ptr = ptr::null_mut();
                }
            }
            com_release(async_op);
        }

        handler_release(handler as *mut c_void);

        if client_ptr.is_null() {
            if did_co_init {
                CoUninitialize();
            }
            return;
        }

        let client_vtbl = *(client_ptr as *mut *const AudioClientVtbl);
        let fmt = WAVEFORMATEX {
            w_format_tag: WAVE_FORMAT_IEEE_FLOAT,
            n_channels: 2,
            n_samples_per_sec: sample_rate,
            n_avg_bytes_per_sec: sample_rate * 8,
            n_block_align: 8,
            w_bits_per_sample: 32,
            cb_size: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // 50 ms buffer duration (in 100-ns units)
        let hr_init = ((*client_vtbl).initialize)(
            client_ptr,
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            500_000,
            0,
            &fmt,
            ptr::null(),
        );
        if hr_init < 0 {
            com_release(client_ptr);
            if did_co_init {
                CoUninitialize();
            }
            return;
        }

        let mut capture_ptr: *mut c_void = ptr::null_mut();
        let hr_svc = ((*client_vtbl).get_service)(
            client_ptr,
            &IID_IAUDIO_CAPTURE_CLIENT,
            &mut capture_ptr,
        );
        if hr_svc < 0 || capture_ptr.is_null() {
            com_release(client_ptr);
            if did_co_init {
                CoUninitialize();
            }
            return;
        }

        let cap_vtbl = *(capture_ptr as *mut *const AudioCaptureClientVtbl);
        if ((*client_vtbl).start)(client_ptr) >= 0 {
            while !stop.load(Ordering::Acquire) {
                let mut packet_frames: u32 = 0;
                if ((*cap_vtbl).get_next_packet_size)(capture_ptr, &mut packet_frames) < 0 {
                    break;
                }
                if packet_frames == 0 {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                }
                while packet_frames > 0 && !stop.load(Ordering::Acquire) {
                    let mut data_ptr: *mut u8 = ptr::null_mut();
                    let mut num_frames: u32 = 0;
                    let mut buf_flags: u32 = 0;
                    let mut dev_pos: u64 = 0;
                    let mut qpc_pos: u64 = 0;
                    let hr_get = ((*cap_vtbl).get_buffer)(
                        capture_ptr,
                        &mut data_ptr,
                        &mut num_frames,
                        &mut buf_flags,
                        &mut dev_pos,
                        &mut qpc_pos,
                    );
                    if hr_get < 0 {
                        break;
                    }
                    if num_frames > 0 {
                        if (buf_flags & AUDCLNT_BUFFERFLAGS_SILENT) != 0 || data_ptr.is_null() {
                            for _ in 0..num_frames {
                                ring.push_frame(0.0, 0.0);
                            }
                        } else {
                            let samples = std::slice::from_raw_parts(
                                data_ptr as *const f32,
                                (num_frames as usize) * 2,
                            );
        let (first, rest) = samples.as_chunks::<2>();
                            for chunk in first {
                                ring.push_frame(chunk[0], chunk[1]);
                            }
                            for chunk in rest.chunks(2) {
                                ring.push_frame(chunk[0], chunk[1]);
                            }
                        }
                        let _ = ((*cap_vtbl).release_buffer)(capture_ptr, num_frames);
                    } else {
                        let _ = ((*cap_vtbl).release_buffer)(capture_ptr, 0);
                    }
                    packet_frames = 0;
                    let _ = ((*cap_vtbl).get_next_packet_size)(capture_ptr, &mut packet_frames);
                }
            }
            let _ = ((*client_vtbl).stop)(client_ptr);
        }

        com_release(capture_ptr);
        com_release(client_ptr);
        if did_co_init {
            CoUninitialize();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{Arc, RunningApp, StereoRingBuffer};

    pub fn list_running_apps() -> Vec<RunningApp> {
        Vec::new()
    }

    pub fn find_pids_for_exes(_exes: &[String]) -> Vec<(String, u32)> {
        Vec::new()
    }

    pub fn open_windows_app_audio_settings() {}

    pub fn open_sound_control_panel() {}

    pub struct AppLoopbackHandle;

    impl AppLoopbackHandle {
        pub fn spawn(_pid: u32, _sample_rate: u32, _ring: Arc<StereoRingBuffer>) -> Self {
            Self
        }
        pub fn stop(&mut self) {}
    }
}

pub use imp::{
    find_pids_for_exes, list_running_apps, open_sound_control_panel,
    open_windows_app_audio_settings, AppLoopbackHandle,
};
