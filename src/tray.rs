use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Restore,
    Quit,
}

#[cfg(target_os = "windows")]
mod imp {
    // Win32 FFI mirrors the Windows API naming (HWND, HICON, NOTIFYICONDATAW, ...);
    // the capitalized acronym names are intentional.
    #![allow(clippy::upper_case_acronyms)]

    use super::{mpsc, Receiver, Sender, TrayAction};
    use eframe::egui;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};

    type HWND = *mut c_void;
    type HINSTANCE = *mut c_void;
    type HICON = *mut c_void;
    type HCURSOR = *mut c_void;
    type HBRUSH = *mut c_void;
    type HMENU = *mut c_void;
    type HBITMAP = *mut c_void;
    type HDC = *mut c_void;
    type HGDIOBJ = *mut c_void;
    type LRESULT = isize;
    type WPARAM = usize;
    type LPARAM = isize;
    type BOOL = i32;
    type UINT = u32;
    type DWORD = u32;
    type LONG = i32;
    type WORD = u16;
    type ATOM = u16;

    const WM_NULL: UINT = 0x0000;
    const WM_CLOSE: UINT = 0x0010;
    const WM_CONTEXTMENU: UINT = 0x007B;
    const WM_LBUTTONUP: UINT = 0x0202;
    const WM_LBUTTONDBLCLK: UINT = 0x0203;
    const WM_RBUTTONUP: UINT = 0x0205;
    const WM_USER: UINT = 0x0400;
    const WM_APP_TRAY: UINT = WM_USER + 1;
    const WM_APP_SHUTDOWN: UINT = WM_USER + 2;

    const HWND_MESSAGE: HWND = (-3isize) as HWND;
    const GWLP_USERDATA: i32 = -21;

    const NIM_ADD: DWORD = 0x0000_0000;
    const NIM_DELETE: DWORD = 0x0000_0002;
    const NIF_MESSAGE: UINT = 0x0000_0001;
    const NIF_ICON: UINT = 0x0000_0002;
    const NIF_TIP: UINT = 0x0000_0004;

    const MF_STRING: UINT = 0x0000_0000;
    const MF_SEPARATOR: UINT = 0x0000_0800;

    const TPM_RIGHTBUTTON: UINT = 0x0002;
    const TPM_BOTTOMALIGN: UINT = 0x0020;
    const TPM_NONOTIFY: UINT = 0x0080;
    const TPM_RETURNCMD: UINT = 0x0100;

    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;

    const BI_RGB: DWORD = 0;
    const DIB_RGB_COLORS: UINT = 0;

    const IDI_APPLICATION: *const u16 = 32512 as *const u16;

    const ID_MENU_RESTORE: usize = 1001;
    const ID_MENU_QUIT: usize = 1002;

    const TRAY_ICON_ID: UINT = 1;
    const APP_WINDOW_TITLE: &str = "Windows Audio Mixer";
    const TRAY_CLASS_NAME: &str = "WinAudioMixerTrayMsgClass";

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct POINT {
        x: LONG,
        y: LONG,
    }

    #[repr(C)]
    struct MSG {
        hwnd: HWND,
        message: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
        time: DWORD,
        pt: POINT,
    }

    #[repr(C)]
    struct WNDCLASSEXW {
        cb_size: UINT,
        style: UINT,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: HINSTANCE,
        h_icon: HICON,
        h_cursor: HCURSOR,
        hbr_background: HBRUSH,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
        h_icon_sm: HICON,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GUID {
        data1: DWORD,
        data2: WORD,
        data3: WORD,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct NOTIFYICONDATAW {
        cb_size: DWORD,
        h_wnd: HWND,
        u_id: UINT,
        u_flags: UINT,
        u_callback_message: UINT,
        h_icon: HICON,
        sz_tip: [u16; 128],
        dw_state: DWORD,
        dw_state_mask: DWORD,
        sz_info: [u16; 256],
        u_timeout_or_version: UINT,
        sz_info_title: [u16; 64],
        dw_info_flags: DWORD,
        guid_item: GUID,
        h_balloon_icon: HICON,
    }

    #[repr(C)]
    struct BITMAPINFOHEADER {
        bi_size: DWORD,
        bi_width: LONG,
        bi_height: LONG,
        bi_planes: WORD,
        bi_bit_count: WORD,
        bi_compression: DWORD,
        bi_size_image: DWORD,
        bi_x_pels_per_meter: LONG,
        bi_y_pels_per_meter: LONG,
        bi_clr_used: DWORD,
        bi_clr_important: DWORD,
    }

    #[repr(C)]
    struct ICONINFO {
        f_icon: BOOL,
        x_hotspot: DWORD,
        y_hotspot: DWORD,
        hbm_mask: HBITMAP,
        hbm_color: HBITMAP,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(lp_module_name: *const u16) -> HINSTANCE;
        fn GetCurrentProcessId() -> DWORD;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(dw_message: DWORD, lp_data: *mut NOTIFYICONDATAW) -> BOOL;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateDIBSection(
            hdc: HDC,
            lpbmi: *const BITMAPINFOHEADER,
            usage: UINT,
            ppv_bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: DWORD,
        ) -> HBITMAP;
        fn CreateBitmap(
            n_width: i32,
            n_height: i32,
            n_planes: UINT,
            n_bit_count: UINT,
            lp_bits: *const c_void,
        ) -> HBITMAP;
        fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
        fn CreateWindowExW(
            dw_ex_style: DWORD,
            lp_class_name: *const u16,
            lp_window_name: *const u16,
            dw_style: DWORD,
            x: i32,
            y: i32,
            n_width: i32,
            n_height: i32,
            h_wnd_parent: HWND,
            h_menu: HMENU,
            h_instance: HINSTANCE,
            lp_param: *mut c_void,
        ) -> HWND;
        fn DefWindowProcW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT;
        fn DestroyWindow(h_wnd: HWND) -> BOOL;
        fn GetMessageW(
            lp_msg: *mut MSG,
            h_wnd: HWND,
            w_msg_filter_min: UINT,
            w_msg_filter_max: UINT,
        ) -> BOOL;
        fn TranslateMessage(lp_msg: *const MSG) -> BOOL;
        fn DispatchMessageW(lp_msg: *const MSG) -> LRESULT;
        fn PostMessageW(h_wnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> BOOL;
        fn PostQuitMessage(n_exit_code: i32);
        fn CreatePopupMenu() -> HMENU;
        fn AppendMenuW(
            h_menu: HMENU,
            u_flags: UINT,
            u_id_new_item: usize,
            lp_new_item: *const u16,
        ) -> BOOL;
        fn TrackPopupMenu(
            h_menu: HMENU,
            u_flags: UINT,
            x: i32,
            y: i32,
            n_reserved: i32,
            h_wnd: HWND,
            prc_rect: *const c_void,
        ) -> BOOL;
        fn DestroyMenu(h_menu: HMENU) -> BOOL;
        fn GetCursorPos(lp_point: *mut POINT) -> BOOL;
        fn SetForegroundWindow(h_wnd: HWND) -> BOOL;
        fn ShowWindow(h_wnd: HWND, n_cmd_show: i32) -> BOOL;
        fn RegisterWindowMessageW(lp_string: *const u16) -> UINT;
        fn LoadIconW(h_instance: HINSTANCE, lp_icon_name: *const u16) -> HICON;
        fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
        fn DestroyIcon(h_icon: HICON) -> BOOL;
        fn EnumWindows(
            lp_enum_func: Option<unsafe extern "system" fn(HWND, LPARAM) -> BOOL>,
            l_param: LPARAM,
        ) -> BOOL;
        fn GetWindowThreadProcessId(h_wnd: HWND, lpdw_process_id: *mut DWORD) -> DWORD;
        fn GetWindowTextW(h_wnd: HWND, lp_string: *mut u16, n_max_count: i32) -> i32;
        #[cfg(target_pointer_width = "64")]
        fn GetWindowLongPtrW(h_wnd: HWND, n_index: i32) -> isize;
        #[cfg(target_pointer_width = "64")]
        fn SetWindowLongPtrW(h_wnd: HWND, n_index: i32, dw_new_long: isize) -> isize;
        #[cfg(target_pointer_width = "32")]
        fn GetWindowLongW(h_wnd: HWND, n_index: i32) -> i32;
        #[cfg(target_pointer_width = "32")]
        fn SetWindowLongW(h_wnd: HWND, n_index: i32, dw_new_long: i32) -> i32;
    }

    #[cfg(target_pointer_width = "64")]
    unsafe fn get_user_data(hwnd: HWND) -> isize {
        GetWindowLongPtrW(hwnd, GWLP_USERDATA)
    }
    #[cfg(target_pointer_width = "64")]
    unsafe fn set_user_data(hwnd: HWND, val: isize) {
        let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, val);
    }
    #[cfg(target_pointer_width = "32")]
    unsafe fn get_user_data(hwnd: HWND) -> isize {
        GetWindowLongW(hwnd, GWLP_USERDATA) as isize
    }
    #[cfg(target_pointer_width = "32")]
    unsafe fn set_user_data(hwnd: HWND, val: isize) {
        let _ = SetWindowLongW(hwnd, GWLP_USERDATA, val as i32);
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy_wide_fixed<const N: usize>(dst: &mut [u16; N], s: &str) {
        let mut i = 0;
        for u in s.encode_utf16() {
            if i + 1 >= N {
                break;
            }
            dst[i] = u;
            i += 1;
        }
        dst[i] = 0;
    }

    unsafe fn create_hicon_from_rgba64(rgba: &[u8]) -> HICON {
        const W: i32 = 64;
        const H: i32 = 64;
        if rgba.len() >= (W * H * 4) as usize {
            let bmi = BITMAPINFOHEADER {
                bi_size: size_of::<BITMAPINFOHEADER>() as DWORD,
                bi_width: W,
                bi_height: -H, // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                bi_size_image: (W * H * 4) as DWORD,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            };
            let mut bits: *mut c_void = ptr::null_mut();
            let hbm_color = CreateDIBSection(
                ptr::null_mut(),
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                ptr::null_mut(),
                0,
            );
            if !hbm_color.is_null() && !bits.is_null() {
                let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (W * H * 4) as usize);
                for (src_px, dst_px) in rgba[..(W * H * 4) as usize]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst.chunks_mut(4))
                {
                    let a = src_px[3] as u16;
                    dst_px[0] = ((src_px[2] as u16 * a) / 255) as u8; // B
                    dst_px[1] = ((src_px[1] as u16 * a) / 255) as u8; // G
                    dst_px[2] = ((src_px[0] as u16 * a) / 255) as u8; // R
                    dst_px[3] = src_px[3]; // A
                }
                let hbm_mask = CreateBitmap(W, H, 1, 1, ptr::null());
                let icon_info = ICONINFO {
                    f_icon: 1,
                    x_hotspot: 0,
                    y_hotspot: 0,
                    hbm_mask,
                    hbm_color,
                };
                let hicon = CreateIconIndirect(&icon_info);
                if !hbm_mask.is_null() {
                    DeleteObject(hbm_mask);
                }
                DeleteObject(hbm_color);
                if !hicon.is_null() {
                    return hicon;
                }
            } else if !hbm_color.is_null() {
                DeleteObject(hbm_color);
            }
        }
        LoadIconW(ptr::null_mut(), IDI_APPLICATION)
    }

    struct EnumSearch {
        pid: DWORD,
        skip_hwnd: HWND,
        title: Vec<u16>,
        found: HWND,
    }

    unsafe extern "system" fn enum_find_app(hwnd: HWND, l_param: LPARAM) -> BOOL {
        let search = &mut *(l_param as *mut EnumSearch);
        if hwnd == search.skip_hwnd {
            return 1;
        }
        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != search.pid {
            return 1;
        }
        let mut buf = [0u16; 128];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len > 0 && &buf[..len as usize] == search.title.as_slice() {
            search.found = hwnd;
            return 0;
        }
        1
    }

    unsafe fn find_app_hwnd(skip_hwnd: HWND) -> HWND {
        let title: Vec<u16> = APP_WINDOW_TITLE.encode_utf16().collect();
        let mut search = EnumSearch {
            pid: GetCurrentProcessId(),
            skip_hwnd,
            title,
            found: ptr::null_mut(),
        };
        EnumWindows(Some(enum_find_app), &mut search as *mut EnumSearch as LPARAM);
        search.found
    }

    struct TrayWinState {
        ctx: egui::Context,
        tx: Sender<TrayAction>,
        nid: NOTIFYICONDATAW,
        hicon: HICON,
        owns_icon: bool,
        taskbar_created_msg: UINT,
        restore_label: Vec<u16>,
        quit_label: Vec<u16>,
        icon_removed: bool,
    }

    impl TrayWinState {
        unsafe fn trigger_restore(&self, tray_hwnd: HWND) {
            let app_hwnd = find_app_hwnd(tray_hwnd);
            if !app_hwnd.is_null() {
                ShowWindow(app_hwnd, SW_SHOW);
                ShowWindow(app_hwnd, SW_RESTORE);
                SetForegroundWindow(app_hwnd);
            }
            let _ = self.tx.send(TrayAction::Restore);
            self.ctx.request_repaint();
        }

        unsafe fn trigger_quit(&self, tray_hwnd: HWND) {
            let _ = self.tx.send(TrayAction::Quit);
            let app_hwnd = find_app_hwnd(tray_hwnd);
            if !app_hwnd.is_null() {
                PostMessageW(app_hwnd, WM_CLOSE, 0, 0);
            }
            self.ctx.request_repaint();
        }

        unsafe fn show_context_menu(&self, tray_hwnd: HWND) {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            AppendMenuW(menu, MF_STRING, ID_MENU_RESTORE, self.restore_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(menu, MF_STRING, ID_MENU_QUIT, self.quit_label.as_ptr());

            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(tray_hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
                pt.x,
                pt.y,
                0,
                tray_hwnd,
                ptr::null(),
            ) as usize;
            PostMessageW(tray_hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);

            if cmd == ID_MENU_RESTORE {
                self.trigger_restore(tray_hwnd);
            } else if cmd == ID_MENU_QUIT {
                self.trigger_quit(tray_hwnd);
            }
        }

        unsafe fn remove_icon(&mut self) {
            if !self.icon_removed {
                Shell_NotifyIconW(NIM_DELETE, &mut self.nid);
                self.icon_removed = true;
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: UINT,
        w_param: WPARAM,
        l_param: LPARAM,
    ) -> LRESULT {
        let ptr = get_user_data(hwnd) as *mut TrayWinState;
        if !ptr.is_null() {
            let state = &mut *ptr;
            if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
                state.icon_removed = false;
                Shell_NotifyIconW(NIM_ADD, &mut state.nid);
                return 0;
            }
            if msg == WM_APP_TRAY {
                let ev = (l_param as usize & 0xFFFF) as UINT;
                if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                    state.trigger_restore(hwnd);
                } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                    state.show_context_menu(hwnd);
                }
                return 0;
            }
            if msg == WM_APP_SHUTDOWN {
                state.remove_icon();
                DestroyWindow(hwnd);
                PostQuitMessage(0);
                return 0;
            }
        }
        DefWindowProcW(hwnd, msg, w_param, l_param)
    }

    pub struct TrayHandle {
        rx: Receiver<TrayAction>,
        hwnd: Arc<AtomicUsize>,
        stop_flag: Arc<AtomicBool>,
        active: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    }

    impl TrayHandle {
        pub fn spawn(
            ctx: egui::Context,
            icon_rgba64: &'static [u8],
            restore_label: &str,
            quit_label: &str,
        ) -> Self {
            let (tx, rx) = mpsc::channel();
            let hwnd_slot = Arc::new(AtomicUsize::new(0));
            let stop_flag = Arc::new(AtomicBool::new(false));
            let active = Arc::new(AtomicBool::new(false));

            let hwnd_bg = hwnd_slot.clone();
            let stop_bg = stop_flag.clone();
            let active_bg = active.clone();
            let restore_w = to_wide_null(restore_label);
            let quit_w = to_wide_null(quit_label);

            let join = thread::Builder::new()
                .name("win-tray".to_string())
                .spawn(move || unsafe {
                    let hinstance = GetModuleHandleW(ptr::null());
                    let class_w = to_wide_null(TRAY_CLASS_NAME);
                    let wcex = WNDCLASSEXW {
                        cb_size: size_of::<WNDCLASSEXW>() as UINT,
                        style: 0,
                        lpfn_wnd_proc: Some(tray_wnd_proc),
                        cb_cls_extra: 0,
                        cb_wnd_extra: 0,
                        h_instance: hinstance,
                        h_icon: ptr::null_mut(),
                        h_cursor: ptr::null_mut(),
                        hbr_background: ptr::null_mut(),
                        lpsz_menu_name: ptr::null(),
                        lpsz_class_name: class_w.as_ptr(),
                        h_icon_sm: ptr::null_mut(),
                    };
                    let _ = RegisterClassExW(&wcex);

                    let empty_w = to_wide_null("");
                    let hwnd = CreateWindowExW(
                        0,
                        class_w.as_ptr(),
                        empty_w.as_ptr(),
                        0,
                        0,
                        0,
                        0,
                        0,
                        HWND_MESSAGE,
                        ptr::null_mut(),
                        hinstance,
                        ptr::null_mut(),
                    );
                    if hwnd.is_null() {
                        return;
                    }

                    let custom_icon = create_hicon_from_rgba64(icon_rgba64);
                    let fallback = LoadIconW(ptr::null_mut(), IDI_APPLICATION);
                    let owns_icon = !custom_icon.is_null() && custom_icon != fallback;
                    let hicon = if !custom_icon.is_null() {
                        custom_icon
                    } else {
                        fallback
                    };

                    let mut nid: NOTIFYICONDATAW = zeroed();
                    nid.cb_size = size_of::<NOTIFYICONDATAW>() as DWORD;
                    nid.h_wnd = hwnd;
                    nid.u_id = TRAY_ICON_ID;
                    nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
                    nid.u_callback_message = WM_APP_TRAY;
                    nid.h_icon = hicon;
                    copy_wide_fixed(&mut nid.sz_tip, APP_WINDOW_TITLE);

                    let tb_msg_w = to_wide_null("TaskbarCreated");
                    let taskbar_created_msg = RegisterWindowMessageW(tb_msg_w.as_ptr());

                    let added = Shell_NotifyIconW(NIM_ADD, &mut nid) != 0;
                    let state = Box::new(TrayWinState {
                        ctx,
                        tx,
                        nid,
                        hicon,
                        owns_icon,
                        taskbar_created_msg,
                        restore_label: restore_w,
                        quit_label: quit_w,
                        icon_removed: !added,
                    });
                    let raw = Box::into_raw(state);
                    set_user_data(hwnd, raw as isize);
                    hwnd_bg.store(hwnd as usize, Ordering::Release);
                    active_bg.store(added, Ordering::Release);

                    if stop_bg.load(Ordering::Acquire) {
                        PostMessageW(hwnd, WM_APP_SHUTDOWN, 0, 0);
                    }

                    let mut msg: MSG = zeroed();
                    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }

                    set_user_data(hwnd, 0);
                    let mut owned = Box::from_raw(raw);
                    owned.remove_icon();
                    if owned.owns_icon && !owned.hicon.is_null() {
                        DestroyIcon(owned.hicon);
                    }
                    active_bg.store(false, Ordering::Release);
                    hwnd_bg.store(0, Ordering::Release);
                })
                .ok();

            Self {
                rx,
                hwnd: hwnd_slot,
                stop_flag,
                active,
                join,
            }
        }

        pub fn try_recv(&self) -> Option<TrayAction> {
            self.rx.try_recv().ok()
        }

        pub fn is_active(&self) -> bool {
            self.active.load(Ordering::Acquire)
        }

        pub fn shutdown(&mut self) {
            self.stop_flag.store(true, Ordering::Release);
            let h = self.hwnd.load(Ordering::Acquire);
            if h != 0 {
                unsafe {
                    PostMessageW(h as HWND, WM_APP_SHUTDOWN, 0, 0);
                }
            }
            if let Some(join) = self.join.take() {
                let _ = join.join();
            }
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            self.shutdown();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::{mpsc, Receiver, TrayAction};
    use eframe::egui;

    pub struct TrayHandle {
        rx: Receiver<TrayAction>,
    }

    impl TrayHandle {
        pub fn spawn(
            _ctx: egui::Context,
            _icon_rgba64: &'static [u8],
            _restore_label: &str,
            _quit_label: &str,
        ) -> Self {
            let (_, rx) = mpsc::channel();
            Self { rx }
        }

        pub fn try_recv(&self) -> Option<TrayAction> {
            self.rx.try_recv().ok()
        }

        pub fn is_active(&self) -> bool {
            false
        }

        pub fn shutdown(&mut self) {}
    }
}

pub use imp::TrayHandle;
