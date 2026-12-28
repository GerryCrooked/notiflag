//! Notiflag desktop client for Windows.
//!
//! One small process per interactive session. It long-polls the server and shows
//! incidents as a shell AppBar (reserved screen edge) on every monitor.
//! It never moves, resizes or otherwise touches windows of other applications.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("This client runs on Windows only.");
}

#[cfg(windows)]
mod entra;
#[cfg(windows)]
mod network;

// Plain logic, tested on any system; used by the Windows part only.
#[cfg_attr(not(windows), allow(dead_code))]
mod offline;
#[cfg_attr(not(windows), allow(dead_code))]
mod session;

#[cfg(windows)]
fn main() {
    win::main()
}

#[cfg(windows)]
mod win {
    use crate::{
        network,
        offline::{self, Net, Offline, Place, Saved, Show, Tracker},
        session,
    };
    use serde::Deserialize;
    use std::{
        collections::{HashMap, HashSet},
        env,
        ffi::c_void,
        fs,
        io::Write,
        mem::{size_of, zeroed},
        path::PathBuf,
        ptr::{null, null_mut},
        sync::{
            atomic::{AtomicBool, AtomicU32, Ordering},
            Mutex, OnceLock,
        },
        thread,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CreateFontIndirectW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, EnumDisplayMonitors,
            FillRect, GetMonitorInfoW, InvalidateRect, ScreenToClient, SelectObject, SetBkMode, SetTextColor,
            DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HDC, HMONITOR, LOGFONTW, MONITORINFO,
            PAINTSTRUCT, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{SHAppBarMessage, ABE_BOTTOM, ABE_TOP, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
                GetMessageW, KillTimer, LoadCursorW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
                SetCursor, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, HTCLIENT, IDC_ARROW, IDC_HAND, IDYES,
                MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_SHOWWINDOW, SW_HIDE, WM_APP, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_ENDSESSION, WM_LBUTTONUP,
                WM_PAINT, WM_SETCURSOR, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_POPUP,
            },
        },
    };

    /// Folder / window name. Resellers can rebrand at build time:
    /// `NOTIFLAG_APP_NAME=Acme cargo build --release`.
    const APP: &str = match option_env!("NOTIFLAG_APP_NAME") {
        Some(name) => name,
        None => "Notiflag",
    };

    /// Build version from CI, falling back to the crate version for local builds.
    const VERSION: &str = match option_env!("NOTIFLAG_BUILD_VERSION") {
        Some(v) => v,
        None => env!("CARGO_PKG_VERSION"),
    };

    const UPDATE_MESSAGE: u32 = WM_APP + 12;
    const WM_POWERBROADCAST: u32 = 0x0218;
    const PBT_APMSUSPEND: WPARAM = 4;
    const PBT_APMRESUMESUSPEND: WPARAM = 7;
    const PBT_APMRESUMEAUTOMATIC: WPARAM = 0x12;
    /// Set once the client said goodbye; cleared when the computer wakes up again.
    static SIGNED_OFF: AtomicBool = AtomicBool::new(false);
    const APPBAR_MESSAGE: u32 = WM_APP + 13;
    const TIMER_ID: usize = 1;
    const HOTKEY_ID: i32 = 1;
    const WM_HOTKEY: u32 = 0x0312;
    const ABN_POSCHANGED: WPARAM = 1;
    const ABN_FULLSCREENAPP: WPARAM = 2;

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        weekday: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        fn GetDpiForWindow(hwnd: HWND) -> u32;
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn EnumWindows(callback: Option<unsafe extern "system" fn(HWND, LPARAM) -> i32>, param: LPARAM) -> i32;
        fn GetClassNameW(hwnd: HWND, buffer: *mut u16, max: i32) -> i32;
        fn GetWindowThreadProcessId(hwnd: HWND, pid: *mut u32) -> u32;
        fn IsWindow(hwnd: HWND) -> i32;
        fn IsWindowVisible(hwnd: HWND) -> i32;
        fn IsIconic(hwnd: HWND) -> i32;
        fn GetWindowRect(hwnd: HWND, rect: *mut RECT) -> i32;
        fn MonitorFromWindow(hwnd: HWND, flags: u32) -> HMONITOR;
        fn IsZoomed(hwnd: HWND) -> i32;
        fn GetWindowLongW(hwnd: HWND, index: i32) -> i32;
        fn GetForegroundWindow() -> HWND;
        fn GetWindowRgn(hwnd: HWND, region: *mut c_void) -> i32;
        fn GetLayeredWindowAttributes(hwnd: HWND, key: *mut u32, alpha: *mut u8, flags: *mut u32) -> i32;
        fn RegisterHotKey(hwnd: HWND, id: i32, modifiers: u32, key: u32) -> i32;
        fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
        fn VkKeyScanW(ch: u16) -> i16;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn GetLocalTime(time: *mut SystemTime);
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn QueryFullProcessImageNameW(process: *mut c_void, flags: u32, buffer: *mut u16, size: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRectRgn(left: i32, top: i32, right: i32, bottom: i32) -> *mut c_void;
        fn PtInRegion(region: *mut c_void, x: i32, y: i32) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmGetWindowAttribute(hwnd: HWND, attribute: u32, value: *mut c_void, size: u32) -> i32;
    }
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            key: isize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            size: *mut u32,
        ) -> i32;
    }

    // ---- data ------------------------------------------------------------------

    #[derive(Clone, Deserialize)]
    struct Config {
        server_url: String,
        client_token: String,
        poll_seconds: Option<u64>,
    }

    #[derive(Clone, Deserialize, Default)]
    #[serde(default)]
    struct Incident {
        id: String,
        title: String,
        message: String,
        severity: String,
        status: String,
        /// Silent alarms: who takes care of it (empty while nobody does).
        claimed_by: String,
        /// Only for the one who took care of it: seconds until the bar offers the all-clear.
        clear_in: Option<u64>,
        /// `clear_in` as a point in time, set when the state arrives.
        #[serde(skip)]
        clear_at: Option<Instant>,
        /// The desktop's own offline message, when the user may hide it.
        #[serde(skip)]
        dismissible: bool,
    }

    #[derive(Clone, Deserialize)]
    #[serde(default)]
    struct Labels {
        error: String,
        warning: String,
        info: String,
        resolved: String,
        /// A silent alarm that got the all-clear. Empty from servers before 0.11: "resolved" then.
        all_clear: String,
        alarm: String,
        /// Claiming a silent alarm. Empty from servers that cannot do it: clicks then do nothing.
        claim_hint: String,
        claim_title: String,
        claim_question: String,
        /// For example "{user} is on it".
        claimed: String,
        /// The all-clear by the one who took care of it. Empty from older servers.
        clear_hint: String,
        clear_question: String,
        /// Hides the offline message. Empty from servers before 0.13.1: only the × then.
        dismiss: String,
    }
    impl Default for Labels {
        fn default() -> Self {
            Self {
                error: "Outage".into(),
                warning: "Degraded".into(),
                info: "Notice".into(),
                resolved: "Resolved".into(),
                all_clear: String::new(),
                alarm: "Silent alarm".into(),
                claim_hint: String::new(),
                claim_title: String::new(),
                claim_question: String::new(),
                claimed: String::new(),
                clear_hint: String::new(),
                clear_question: String::new(),
                dismiss: String::new(),
            }
        }
    }

    #[derive(Clone, Deserialize)]
    #[serde(default)]
    struct Display {
        position: String,
        all_monitors: bool,
        height_px: i32,
        initial_height_px: i32,
        initial_seconds: u64,
        over_fullscreen: bool,
        /// Full-screen Remote Desktop: "overlay", "windowed" or "hide".
        rdp_mode: String,
        labels: Labels,
        /// Kind of message -> "alias:<Windows sound>" or "file:<hash>"; missing kinds are silent.
        sounds: HashMap<String, String>,
        /// The message this desktop shows on its own when the server is out of reach.
        offline: Offline,
    }
    impl Default for Display {
        fn default() -> Self {
            Self {
                position: "top".into(),
                all_monitors: true,
                height_px: 44,
                initial_height_px: 88,
                initial_seconds: 5,
                over_fullscreen: true,
                rdp_mode: "hide".into(),
                labels: Labels::default(),
                sounds: HashMap::new(),
                offline: Offline::default(),
            }
        }
    }
    impl Display {
        fn normalized(mut self) -> Self {
            self.height_px = self.height_px.clamp(24, 160);
            self.initial_height_px = self.initial_height_px.clamp(self.height_px, 300);
            self.initial_seconds = self.initial_seconds.min(60);
            self
        }
    }

    /// Silent alarm settings; sent by the server only while the alarm is switched on.
    #[derive(Clone, Deserialize, Default, PartialEq)]
    #[serde(default)]
    struct Alarm {
        hotkey: String,
        /// The key combination has to be pressed twice within a few seconds.
        double_press: bool,
    }

    #[derive(Deserialize)]
    struct ServerState {
        #[serde(default)]
        rev: Option<u64>,
        #[serde(default)]
        incidents: Vec<Incident>,
        #[serde(default)]
        display: Display,
        #[serde(default)]
        alarm: Option<Alarm>,
        /// Present when the server targets Entra ID recipients: its app registration.
        #[serde(default)]
        entra: Option<EntraInfo>,
    }

    #[derive(Deserialize)]
    struct EntraInfo {
        client_id: String,
    }

    #[derive(Clone, Copy)]
    struct Bar {
        hwnd: usize,
        bounds: RECT,
        primary: bool,
        registered: bool,
        height: i32,
        at_top: bool,
        /// A Remote Desktop session fills this monitor and shows its own bar; ours stays away.
        suppressed: bool,
        /// Consecutive checks that disagreed with `suppressed` (debounce).
        flips: u8,
    }

    struct Ui {
        controller: usize,
        incidents: Vec<Incident>,
        /// How many alarms offered the all-clear at the last tick (redraw when it changes).
        clear_ready: usize,
        index: usize,
        display: Display,
        bars: Vec<Bar>,
        emphasized_until: Option<Instant>,
        last_rotation: Instant,
        /// False until the first answer from the server: messages that are already there when the
        /// client starts make no sound.
        started: bool,
    }

    static UI: OnceLock<Mutex<Ui>> = OnceLock::new();
    /// Settings and counters for the message shown while the server is out of reach.
    static OFFLINE: OnceLock<Mutex<OfflineState>> = OnceLock::new();

    struct OfflineState {
        cfg: Offline,
        tracker: Tracker,
        /// What is on screen now, for one log line per change.
        shown: Show,
        place: Place,
    }

    fn offline_state() -> std::sync::MutexGuard<'static, OfflineState> {
        OFFLINE.get().expect("offline").lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    /// Set by the cause check to end the pause between attempts at the server early.
    static RETRY_NOW: (Mutex<bool>, std::sync::Condvar) = (Mutex::new(false), std::sync::Condvar::new());

    /// Waits `pause` or until the cause check asks for an attempt now; true when asked.
    fn pause_or_retry(pause: Duration) -> bool {
        let (flag, wake) = &RETRY_NOW;
        let guard = flag.lock().unwrap_or_else(|p| p.into_inner());
        let (mut guard, _) = wake.wait_timeout_while(guard, pause, |asked| !*asked).unwrap_or_else(|p| p.into_inner());
        std::mem::take(&mut *guard)
    }

    fn retry_now() {
        let (flag, wake) = &RETRY_NOW;
        *flag.lock().unwrap_or_else(|p| p.into_inner()) = true;
        wake.notify_all();
    }
    /// Connection currently in use, for sending a silent alarm from another thread.
    static CONNECTION: Mutex<Option<Config>> = Mutex::new(None);
    /// The session's current Entra ID token, for requests outside the poll loop (alarm claims).
    static IDENTITY: Mutex<Option<String>> = Mutex::new(None);
    /// Hotkey registered for the silent alarm (normalised text from the server), if any.
    static HOTKEY: Mutex<Option<String>> = Mutex::new(None);
    /// Set while the "take care of it" question is open, so a second click does not open another.
    static CLAIM_OPEN: AtomicBool = AtomicBool::new(false);
    /// Whether the hotkey has to be pressed twice (from the server).
    static DOUBLE_PRESS: AtomicBool = AtomicBool::new(false);
    /// First press of a double press, waiting for the second.
    static FIRST_PRESS: Mutex<Option<Instant>> = Mutex::new(None);
    /// The second press has to follow within this time.
    const DOUBLE_PRESS_WINDOW: Duration = Duration::from_secs(3);
    /// When the last alarm was sent; a second press shortly after is ignored.
    static LAST_ALARM: Mutex<Option<Instant>> = Mutex::new(None);
    static PENDING: OnceLock<Mutex<Option<ServerState>>> = OnceLock::new();
    /// Set while we talk to the shell, so our own position changes do not re-enter `layout`.
    static IN_LAYOUT: AtomicBool = AtomicBool::new(false);
    /// "TaskbarCreated": broadcast when Explorer restarts and all appbar registrations are lost.
    static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

    fn ui() -> std::sync::MutexGuard<'static, Ui> {
        UI.get().expect("ui").lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    fn topmost() -> HWND {
        -1isize as HWND
    }
    fn bottom() -> HWND {
        1isize as HWND
    }

    // ---- Entra ID test ----------------------------------------------------------

    /// Writes the report to %LOCALAPPDATA%\<APP>\entra-test.txt and shows it.
    fn entra_test(client_id: &str) {
        let report = if client_id.len() == 36 && client_id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            // The verdict first, so it is the first thing seen in the window and in a support ticket.
            let report = crate::entra::test_report(client_id);
            let (result, rest) = report.split_once('\n').unwrap_or((&report, ""));
            format!("{result}\n{APP} client {VERSION}, user {}\n{rest}", env::var("USERNAME").unwrap_or_default())
        } else {
            "Usage: notiflag-client.exe --entra-test <Application (client) ID>".to_string()
        };
        if let Some(base) = env::var_os("LOCALAPPDATA") {
            let dir = PathBuf::from(base).join(APP);
            let _ = fs::create_dir_all(&dir);
            let _ = fs::write(dir.join("entra-test.txt"), &report);
        }
        let text = wide(&report);
        let title = wide(&format!("{APP} – Entra ID test"));
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_SETFOREGROUND) };
    }

    // ---- logging ---------------------------------------------------------------

    /// Appends one line to %LOCALAPPDATA%\<APP>\client.log. Never logs the token.
    fn log(message: &str) {
        let Some(base) = env::var_os("LOCALAPPDATA") else { return };
        let dir = PathBuf::from(base).join(APP);
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("client.log");
        if fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
            let _ = fs::remove_file(&path);
        }
        let mut now: SystemTime = unsafe { zeroed() };
        unsafe { GetLocalTime(&mut now) };
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                file,
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}",
                now.year, now.month, now.day, now.hour, now.minute, now.second, message
            );
        }
    }

    // ---- configuration -----------------------------------------------------------

    fn config_path() -> PathBuf {
        let base = env::var_os("PROGRAMDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\ProgramData"));
        Some(base.join(APP).join("client.json"))
            .filter(|path| path.exists())
            .unwrap_or_else(|| env::current_exe().unwrap_or_default().with_file_name("client.json"))
    }

    /// Server and token from HKLM\Software\<APP>, written by the MSI installer.
    fn registry_config() -> Option<(String, String)> {
        Some((registry_value(APP, "ServerUrl")?, registry_value(APP, "ClientToken")?))
    }

    /// One machine-wide value under HKLM\Software\<app>.
    fn registry_value(app: &str, name: &str) -> Option<String> {
        let key = wide(&format!("Software\\{app}"));
        let value = wide(name);
        let mut buffer = [0u16; 1024];
        let mut size = (buffer.len() * 2) as u32;
        let status = unsafe {
            RegGetValueW(
                0x8000_0002u32 as i32 as isize, // HKEY_LOCAL_MACHINE
                key.as_ptr(),
                value.as_ptr(),
                2, // RRF_RT_REG_SZ
                null_mut(),
                buffer.as_mut_ptr() as *mut c_void,
                &mut size,
            )
        };
        if status != 0 {
            return None;
        }
        let chars = (size as usize / 2).min(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..chars]);
        let text = text.trim_matches(char::from(0)).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    fn file_config() -> Option<Config> {
        let path = config_path();
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(e) => {
                log(&format!("no registry configuration and cannot read {}: {e}", path.display()));
                return None;
            }
        };
        // Windows PowerShell 5.1 writes a UTF-8 BOM; accept it.
        match serde_json::from_str(raw.trim_start_matches('\u{feff}')) {
            Ok(cfg) => Some(cfg),
            Err(e) => {
                log(&format!("invalid {}: {e}", path.display()));
                None
            }
        }
    }

    /// Registry (MSI installation) first, then client.json (script installation, testing).
    fn load_config() -> Option<Config> {
        let cfg = match registry_config() {
            Some((server_url, client_token)) => Config { server_url, client_token, poll_seconds: None },
            None => file_config()?,
        };
        let url = cfg.server_url.trim();
        let local = url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost");
        if !url.starts_with("https://") && !local {
            log("server_url must start with https://");
            return None;
        }
        Some(cfg)
    }

    /// The MSI may be installed without server and token (UNCONFIGURED=1) and get them later, for example from
    /// Group Policy. Looks for changes every 30 seconds and logs a problem only once.
    fn wait_for_config() -> Config {
        let sources = || (registry_config(), fs::read_to_string(config_path()).ok());
        loop {
            let seen = sources();
            if let Some(cfg) = load_config() {
                return cfg;
            }
            log("no usable configuration yet, waiting for server and token");
            while sources() == seen {
                thread::sleep(Duration::from_secs(30));
            }
        }
    }

    // ---- network ---------------------------------------------------------------

    fn state_url(cfg: &Config) -> String {
        format!("{}/api/client/state", cfg.server_url.trim().trim_end_matches('/'))
    }

    fn worker(controller: usize, mut cfg: Config) {
        let user = env::var("USERNAME").unwrap_or_default();
        let computer = env::var("COMPUTERNAME").unwrap_or_default();
        // Asked once: the role only changes with a restart of Windows.
        let terminal = session::terminal_server();
        if terminal {
            log("this computer is a terminal server");
        }
        let mut url = state_url(&cfg);
        let agent = match reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(45))
            .user_agent(format!("notiflag-client/{VERSION}"))
            .build()
        {
            Ok(agent) => agent,
            Err(e) => {
                log(&format!("http client: {e}"));
                return;
            }
        };
        let mut rev: Option<u64> = None;
        let mut failures: u64 = 0;
        // Failed attempts for the pause between them; set back when the cause check asks for an
        // attempt now.
        let mut backoff: u64 = 0;
        let mut identity = crate::entra::Identity::default();
        *CONNECTION.lock().unwrap_or_else(|p| p.into_inner()) = Some(cfg.clone());
        loop {
            // Said goodbye (shutdown, sign-out, sleep): no new contact that would undo it. Waking
            // up clears it; should Windows not say so, a minute awake does too.
            let mut quiet = 0;
            while SIGNED_OFF.load(Ordering::Relaxed) && quiet < 60 {
                thread::sleep(Duration::from_secs(1));
                quiet += 1;
            }
            SIGNED_OFF.store(false, Ordering::Relaxed);
            // A reinstall with a new server or token takes effect without restarting the client.
            if let Some((server_url, client_token)) = registry_config() {
                let https = server_url.starts_with("https://")
                    || server_url.starts_with("http://127.0.0.1")
                    || server_url.starts_with("http://localhost");
                if https && (server_url != cfg.server_url || client_token != cfg.client_token) {
                    log(&format!("configuration changed, now using {server_url}"));
                    cfg = Config { server_url, client_token, poll_seconds: cfg.poll_seconds };
                    *CONNECTION.lock().unwrap_or_else(|p| p.into_inner()) = Some(cfg.clone());
                    url = state_url(&cfg);
                    rev = None;
                    if let Ok(mut pending) = PENDING.get().expect("pending").lock() {
                        *pending = Some(ServerState {
                            rev: None,
                            incidents: Vec::new(),
                            display: Display::default(),
                            alarm: None,
                            entra: None,
                        });
                    }
                }
            }
            let mut request = agent.get(&url).bearer_auth(cfg.client_token.trim()).query(&[
                ("user", user.as_str()),
                ("computer", computer.as_str()),
                ("version", VERSION),
                ("terminal", if terminal { "1" } else { "0" }),
            ]);
            if let Some(token) = identity.current() {
                // Proof of the Entra ID account, checked by the server; never logged.
                request = request.header("X-Notiflag-Identity", token);
            }
            if let Some(current) = rev {
                // Long-poll: the server answers as soon as something changes.
                request = request.query(&[("rev", current.to_string()), ("wait", "25".to_string())]);
            }
            let attempt = Instant::now();
            let mut remote = None;
            let result = request
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| {
                    remote = r.remote_addr();
                    r.json::<serde_json::Value>()
                })
                .map_err(|e| e.to_string())
                .and_then(|value| {
                    // The display settings as sent, for offline.json.
                    let display = value.get("display").cloned();
                    serde_json::from_value::<ServerState>(value).map(|s| (s, display)).map_err(|e| e.to_string())
                });
            match result {
                Ok((state, display)) => {
                    if failures > 0 {
                        log("connection restored");
                    }
                    failures = 0;
                    backoff = 0;
                    // A request for an attempt now that came in meanwhile is answered.
                    *RETRY_NOW.0.lock().unwrap_or_else(|p| p.into_inner()) = false;
                    offline_answered(&state.display.offline, display, remote);
                    fetch_sounds(&agent, &cfg, &state.display.sounds);
                    if let Some(line) = identity.update(state.entra.as_ref().map(|e| e.client_id.as_str())) {
                        log(&line);
                    }
                    *IDENTITY.lock().unwrap_or_else(|p| p.into_inner()) = identity.current().map(str::to_owned);
                    let long_poll = state.rev.is_some();
                    rev = state.rev;
                    if let Ok(mut pending) = PENDING.get().expect("pending").lock() {
                        *pending = Some(state);
                    }
                    unsafe { PostMessageW(controller as HWND, UPDATE_MESSAGE, 0, 0) };
                    // Servers without long-poll support are polled at a fixed interval.
                    thread::sleep(if long_poll {
                        Duration::from_millis(200)
                    } else {
                        Duration::from_secs(cfg.poll_seconds.unwrap_or(10).clamp(5, 300))
                    });
                }
                Err(e) => {
                    // Offline: keep showing the last known state; never invent an all-clear.
                    failures += 1;
                    if failures == 1 || failures.is_multiple_of(30) {
                        log(&format!("server unreachable ({failures}x): {e}"));
                    }
                    offline_state().tracker.failed(Instant::now(), &clock(), attempt);
                    rev = None;
                    // 5 s, 10 s, … at most 60 s; the web interface shows the same numbers.
                    backoff += 1;
                    if pause_or_retry(offline::wait_after(backoff)) {
                        backoff = 0;
                    }
                }
            }
        }
    }

    /// Tells the server that this computer goes away on purpose (sign-out, shutdown, sleep), so
    /// it does not count as "stopped contacting the server". Waits two seconds at most: Windows
    /// does not wait long, and a missing goodbye only means the computer shows up in that list.
    /// `reason` as in session.rs; servers before 0.14 ignore it.
    fn say_goodbye(why: &str, reason: &'static str) {
        SIGNED_OFF.store(true, Ordering::Relaxed);
        let Some(cfg) = CONNECTION.lock().unwrap_or_else(|p| p.into_inner()).clone() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let url = format!("{}/api/client/bye", cfg.server_url.trim().trim_end_matches('/'));
            let user = env::var("USERNAME").unwrap_or_default();
            let computer = env::var("COMPUTERNAME").unwrap_or_default();
            let sent = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(2))
                .user_agent(format!("notiflag-client/{VERSION}"))
                .build()
                .and_then(|agent| {
                    agent
                        .post(url)
                        .bearer_auth(cfg.client_token.trim())
                        .query(&[
                            ("user", user.as_str()),
                            ("computer", computer.as_str()),
                            ("version", VERSION),
                            ("reason", reason),
                        ])
                        .send()
                })
                .and_then(|r| r.error_for_status())
                .is_ok();
            let _ = tx.send(sent);
        });
        let sent = rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false);
        log(&format!("{why}: goodbye {}", if sent { "sent" } else { "not sent" }));
    }

    // ---- server out of reach -------------------------------------------------------
    //
    // After the time or number of attempts the admin chose, the desktop shows a message of its
    // own, first in line and without a sound. With cross-check targets it tells a network outage
    // (everyone sees it) from an outage of the server alone (only admin recipients see theirs).

    fn offline_path() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join(APP).join("offline.json"))
    }

    /// Local time as HH:MM, for `{since}`.
    fn clock() -> String {
        let mut now: SystemTime = unsafe { zeroed() };
        unsafe { GetLocalTime(&mut now) };
        format!("{:02}:{:02}", now.hour, now.minute)
    }

    /// At the start: the settings kept from the last answer, and how the bar looked then.
    fn offline_start() -> Option<Display> {
        let (cfg, display, place) = match offline_path().map(|path| offline::load(&path)) {
            Some(Ok(Some(saved))) => {
                log("offline settings loaded");
                let display = saved.display.and_then(|d| serde_json::from_value::<Display>(d).ok());
                (saved.offline, display, saved.place)
            }
            Some(Err(e)) => {
                log(&format!("offline.json ignored: {e}"));
                (Offline::default(), None, Place::default())
            }
            _ => (Offline::default(), None, Place::default()),
        };
        let _ = OFFLINE.set(Mutex::new(OfflineState {
            cfg,
            tracker: Tracker::new(Instant::now()),
            shown: Show::Nothing,
            place,
        }));
        display.map(Display::normalized)
    }

    /// An answer from the server: counters back to zero, settings kept on disk when they changed.
    /// Learns the network the answer came through (`remote`: the server's address).
    fn offline_answered(cfg: &Offline, display: Option<serde_json::Value>, remote: Option<std::net::SocketAddr>) {
        let learned = (cfg.enabled && cfg.quiet_away).then(|| {
            let adapters = network::adapters().unwrap_or_default();
            (remote.and_then(|to| network::towards(&adapters, to)), network::wired())
        });
        let (cfg, place) = {
            let mut state = offline_state();
            state.tracker.answered();
            state.cfg = cfg.clone().merged(&state.cfg).normalized();
            match learned {
                Some((net, wired)) => state.place.learn(net, wired),
                None => state.place = Place::default(),
            }
            (state.cfg.clone(), state.place.clone())
        };
        // Sounds and the offline block itself are not part of the look.
        let display = display.map(|mut d| {
            if let Some(map) = d.as_object_mut() {
                map.remove("sounds");
                map.remove("offline");
            }
            d
        });
        let Some(path) = offline_path() else { return };
        match offline::store(&path, &Saved { offline: cfg.clone(), display, place }) {
            Ok(true) if cfg.enabled => log("offline settings saved"),
            Ok(true) => log("offline settings removed"),
            Ok(false) => {}
            Err(e) => log(&format!("offline.json not written: {e}")),
        }
    }

    /// Looks for the cause while the server is away (at most every 30 seconds).
    fn offline_checker() {
        let agent = reqwest::blocking::Client::builder()
            .timeout(offline::CHECK_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            // Only "does anything answer?": nothing is sent and nothing read is trusted, so an
            // internal or expired certificate must not count as "not reachable".
            .danger_accept_invalid_certs(true)
            .danger_accept_invalid_hostnames(true)
            .user_agent(format!("notiflag-client/{VERSION}"))
            .build();
        let http: std::sync::Arc<dyn Fn(&str) -> bool + Send + Sync> = match agent {
            // Any answer counts, error pages too; only no answer at all does not.
            Ok(agent) => std::sync::Arc::new(move |url: &str| agent.get(url).send().is_ok()),
            Err(_) => std::sync::Arc::new(|_: &str| false),
        };
        loop {
            thread::sleep(Duration::from_secs(1));
            let (due, without_network, checks) = {
                let state = offline_state();
                let due = state.tracker.check_now(&state.cfg, Instant::now());
                (due, state.tracker.without_network(), if due { state.cfg.checks.clone() } else { Vec::new() })
            };
            if !due {
                // Only asks Windows, no network traffic: the message goes away sooner.
                if without_network {
                    let up = network::up(network::adapters().as_deref());
                    if offline_state().tracker.network(up) {
                        log("network is back, trying the server again now");
                        retry_now();
                    }
                }
                continue;
            }
            let started = Instant::now();
            // No network on this computer: nothing else to ask, and no target is contacted.
            let adapters = network::adapters();
            let up = network::up(adapters.as_deref());
            if let (true, Some(list)) = (up, &adapters) {
                // In a network where the server was never reached (at home without the VPN, a
                // hotel, a phone's hotspot) nothing is broken, and the targets are none of its
                // business.
                let now: Vec<Net> = list.iter().map(|a| a.net.clone()).collect();
                let mut state = offline_state();
                if state.cfg.quiet_away && !state.place.known(&now) {
                    if state.tracker.failures() > 0 && state.tracker.elsewhere(started) {
                        log("in a network where the server was never reached, nothing is shown");
                    }
                    continue;
                }
            }
            let outcomes = if up { offline::run_checks(&checks, http.clone()) } else { Vec::new() };
            let cause = offline::cause(up, &checks, &outcomes);
            let mut state = offline_state();
            // The server came back meanwhile: this result belongs to the outage that ended.
            if state.tracker.failures() == 0 {
                continue;
            }
            let found = state.tracker.checked(started, cause);
            if found.changed {
                let shown = if up { &checks[..] } else { &[] };
                log(&offline::describe(cause, shown, &outcomes));
            }
            let mobile = state.cfg.quiet_away && state.place.mobile(network::on_battery());
            if state.tracker.mobile(mobile) {
                log("no network after Wi-Fi or on battery, nothing is shown");
            }
            if found.retry {
                drop(state);
                log("trying the server again now");
                retry_now();
            }
        }
    }

    /// Puts the offline message in front of the messages on screen, takes it away or leaves
    /// things as they are. Returns whether the list changed.
    fn sync_offline(ui: &mut Ui) -> bool {
        let wanted = {
            let mut state = offline_state();
            let show = state.tracker.show(&state.cfg, Instant::now());
            let dismissible = state.cfg.dismiss;
            if show != state.shown {
                log(&match show {
                    Show::Users(cause) => format!("offline message shown ({})", cause.key()),
                    Show::Admins => "offline message for admins shown (server_only)".into(),
                    Show::Nothing => "offline message removed".into(),
                });
                state.shown = show;
            }
            (show != Show::Nothing).then(|| {
                let (title, message) = offline::texts(&state.cfg, show, state.tracker.since());
                let id = if show == Show::Admins { offline::ADMINS_ID } else { offline::USERS_ID };
                Incident {
                    id: id.into(),
                    title,
                    message,
                    severity: state.cfg.severity.clone(),
                    status: "active".into(),
                    dismissible,
                    ..Incident::default()
                }
            })
        };
        let is_ours = |i: &Incident| i.id == offline::USERS_ID || i.id == offline::ADMINS_ID;
        let current = ui.incidents.iter().find(|i| is_ours(i));
        let same = match (current, &wanted) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.id == b.id
                    && a.title == b.title
                    && a.message == b.message
                    && a.severity == b.severity
                    && a.dismissible == b.dismissible
            }
            _ => false,
        };
        if same {
            return false;
        }
        let appears = current.is_none();
        ui.incidents.retain(|i| !is_ours(i));
        if let Some(incident) = wanted {
            ui.incidents.insert(0, incident);
            // As big as a new message for a few seconds, but without a sound.
            if appears && ui.display.initial_seconds > 0 {
                ui.emphasized_until = Some(Instant::now() + Duration::from_secs(ui.display.initial_seconds));
                ui.index = 0;
            }
        }
        if ui.incidents.is_empty() {
            ui.emphasized_until = None;
        }
        if ui.index >= ui.incidents.len() {
            ui.index = 0;
        }
        true
    }

    /// Font height in a bar of this height.
    fn font_px(height: i32) -> i32 {
        (height * 2 / 5).clamp(12, 60)
    }

    fn dismiss_text(labels: &Labels) -> String {
        format!("\u{00D7} {}", labels.dismiss.trim()).trim_end().to_string()
    }

    /// Width of the part at the right end of the offline message that hides it. Estimated from the
    /// text, so painting and clicking agree without a drawing context. On a narrow bar at most a
    /// third; the text is then cut off, the × stays.
    fn dismiss_width(labels: &Labels, height: i32, width: i32) -> i32 {
        // Tenths of the font height: CJK characters are as wide as high.
        let tenths: i32 = dismiss_text(labels).chars().map(|c| if c >= '\u{2E80}' { 11 } else { 6 }).sum();
        (font_px(height) * tenths / 10 + height * 2 / 3).min(width / 3)
    }

    /// Whether the mouse is on "hide" of the offline message.
    unsafe fn dismiss_under_cursor(hwnd: HWND) -> bool {
        let mut rect: RECT = zeroed();
        GetClientRect(hwnd, &mut rect);
        let mut at = zeroed();
        if GetCursorPos(&mut at) == 0 || ScreenToClient(hwnd, &mut at) == 0 {
            return false;
        }
        let ui = ui();
        let (left, main) = shown(&ui);
        // The width of the part the message is painted in, as in `paint`.
        let part = if left.is_some() { rect.right - rect.right * 2 / 5 } else { rect.right };
        main.is_some_and(|i| i.dismissible) && at.x >= rect.right - dismiss_width(&ui.display.labels, rect.bottom, part)
    }

    /// The user hides the offline message until the server answers again.
    unsafe fn dismiss_offline() {
        offline_state().tracker.dismiss();
        log("offline message hidden by the user until the server answers again");
        sync_offline(&mut ui());
        layout(false);
        redraw();
    }

    // ---- silent alarm ------------------------------------------------------------
    //
    // The admin can let users raise a silent alarm with a hotkey. The hotkey is registered
    // only while the server says the alarm is on. Pressing it sends one request to the server
    // and shows nothing on this desktop; the outcome is written to client.log only.

    /// "Ctrl+Shift+F12" -> (MOD_* flags, virtual key) for the current keyboard layout.
    fn parse_hotkey(text: &str) -> Option<(u32, u32)> {
        let mut modifiers = 0x4000; // MOD_NOREPEAT
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => modifiers |= 0x0002,
                "alt" => modifiers |= 0x0001,
                "shift" => modifiers |= 0x0004,
                "win" => modifiers |= 0x0008,
                lower => {
                    let mut chars = part.chars();
                    key = match (chars.next(), chars.next()) {
                        (Some(c), None) => {
                            // The key that types this character on the user's layout (Ü on German keyboards).
                            let c = c.to_lowercase().next().unwrap_or(c);
                            let mut units = [0u16; 2];
                            if c.encode_utf16(&mut units).len() != 1 {
                                return None;
                            }
                            let scan = unsafe { VkKeyScanW(units[0]) };
                            if scan == -1 {
                                return None;
                            }
                            Some((scan as u16 & 0xff) as u32)
                        }
                        _ => {
                            let n: u32 = lower.strip_prefix('f')?.parse().ok()?;
                            (1..=24).contains(&n).then_some(0x70 + n - 1) // VK_F1..VK_F24
                        }
                    };
                }
            }
        }
        Some((modifiers, key?))
    }

    /// Registers, changes or removes the hotkey. Runs on the window thread.
    unsafe fn set_hotkey(wanted: Option<&str>) {
        let mut current = HOTKEY.lock().unwrap_or_else(|p| p.into_inner());
        if current.as_deref() == wanted {
            return;
        }
        let controller = ui().controller as HWND;
        if current.take().is_some() {
            UnregisterHotKey(controller, HOTKEY_ID);
            log("silent alarm: hotkey removed");
        }
        let Some(text) = wanted else { return };
        // Remember the wish even when it fails, so it is not retried on every update.
        *current = Some(text.to_string());
        match parse_hotkey(text) {
            Some((modifiers, key)) if RegisterHotKey(controller, HOTKEY_ID, modifiers, key) != 0 => {
                log(&format!("silent alarm: hotkey {text} ready"));
            }
            Some(_) => log(&format!(
                "silent alarm: hotkey {text} could not be registered (another program uses it, error {})",
                GetLastError()
            )),
            None => log(&format!("silent alarm: hotkey {text} does not exist on this keyboard layout")),
        }
    }

    /// The hotkey was pressed: raise the alarm, or with double press wait for the second press.
    fn hotkey_pressed() {
        if !DOUBLE_PRESS.load(Ordering::Relaxed) {
            return raise_alarm();
        }
        let mut first = FIRST_PRESS.lock().unwrap_or_else(|p| p.into_inner());
        if first.is_some_and(|at| at.elapsed() <= DOUBLE_PRESS_WINDOW) {
            *first = None;
            drop(first);
            raise_alarm();
        } else {
            *first = Some(Instant::now());
            log("silent alarm: first press, waiting for the second");
        }
    }

    /// Sends the alarm in the background, retrying for about a minute if the server is unreachable.
    fn raise_alarm() {
        {
            let mut last = LAST_ALARM.lock().unwrap_or_else(|p| p.into_inner());
            if last.is_some_and(|at| at.elapsed() < Duration::from_secs(10)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let Some(cfg) = CONNECTION.lock().unwrap_or_else(|p| p.into_inner()).clone() else { return };
        thread::spawn(move || {
            let user = env::var("USERNAME").unwrap_or_default();
            let computer = env::var("COMPUTERNAME").unwrap_or_default();
            let url = format!("{}/api/client/alarm", cfg.server_url.trim().trim_end_matches('/'));
            let Ok(agent) = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent(format!("notiflag-client/{VERSION}"))
                .build()
            else {
                return;
            };
            // In a remote session help is needed at the computer in front of it.
            let device = session::device().unwrap_or_default();
            let body = serde_json::json!({"user": user, "computer": computer, "device": device});
            // The rules of the silent alarm may depend on the Entra ID account.
            let token = IDENTITY.lock().unwrap_or_else(|p| p.into_inner()).clone();
            for attempt in 1..=6u32 {
                let mut request = agent.post(&url).bearer_auth(cfg.client_token.trim()).json(&body);
                if let Some(token) = token.as_deref() {
                    request = request.header("X-Notiflag-Identity", token);
                }
                match request.send() {
                    Ok(r) if r.status().is_success() => {
                        let answer = r.text().unwrap_or_default();
                        log(&format!("silent alarm: sent ({})", answer.trim()));
                        return;
                    }
                    // Refused (switched off, unknown computer): retrying will not help.
                    Ok(r) if r.status().is_client_error() => {
                        log(&format!("silent alarm: refused by the server ({})", r.status()));
                        return;
                    }
                    Ok(r) => log(&format!("silent alarm: server error {} (try {attempt})", r.status())),
                    Err(e) => log(&format!("silent alarm: server unreachable (try {attempt}): {e}")),
                }
                thread::sleep(Duration::from_secs(2u64 << attempt.min(4)));
            }
            log("silent alarm: giving up");
        });
    }

    /// Tells the server that the user at this desktop takes care of an alarm. The bar shows
    /// the result with the next update; a refusal (someone else was quicker) is only logged.
    fn send_claim(id: String, action: &'static str) {
        let Some(cfg) = CONNECTION.lock().unwrap_or_else(|p| p.into_inner()).clone() else { return };
        thread::spawn(move || {
            let user = env::var("USERNAME").unwrap_or_default();
            let computer = env::var("COMPUTERNAME").unwrap_or_default();
            let url = format!("{}/api/client/alarm/{action}", cfg.server_url.trim().trim_end_matches('/'));
            let Ok(agent) = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent(format!("notiflag-client/{VERSION}"))
                .build()
            else {
                return;
            };
            let body = serde_json::json!({"id": id, "user": user, "computer": computer});
            let token = IDENTITY.lock().unwrap_or_else(|p| p.into_inner()).clone();
            for attempt in 1..=4u32 {
                let mut request = agent.post(&url).bearer_auth(cfg.client_token.trim()).json(&body);
                if let Some(token) = token.as_deref() {
                    request = request.header("X-Notiflag-Identity", token);
                }
                match request.send() {
                    Ok(r) if r.status().is_success() => {
                        log(if action == "claim" {
                            "silent alarm: taken care of by this user"
                        } else {
                            "silent alarm: all-clear sent"
                        });
                        return;
                    }
                    Ok(r) if r.status().is_client_error() => {
                        let why = r.text().unwrap_or_default();
                        log(&format!("silent alarm: {action} refused ({})", why.trim()));
                        return;
                    }
                    Ok(r) => log(&format!("silent alarm: {action}, server error {} (try {attempt})", r.status())),
                    Err(e) => log(&format!("silent alarm: {action}, server unreachable (try {attempt}): {e}")),
                }
                thread::sleep(Duration::from_secs(2));
            }
        });
    }

    /// True when the one who took care of this alarm may send the all-clear now.
    fn clear_ready(i: &Incident) -> bool {
        !i.claimed_by.is_empty() && i.clear_at.is_some_and(|at| Instant::now() >= at)
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Click {
        Claim,
        Clear,
    }

    /// The silent alarm under the horizontal position `x` of a bar `width` wide, with what a
    /// click on it does: claim it while nobody does, or send the all-clear when this desktop
    /// claimed it a while ago. Nothing in between.
    fn claimable_at(ui: &Ui, x: i32, width: i32) -> Option<(Incident, Click)> {
        let labels = &ui.display.labels;
        let (left, main) = shown(ui);
        let under = match left {
            Some(alarm) => (x < width * 2 / 5).then_some(alarm),
            None => main.filter(|i| i.status == "active" && i.severity == "alarm"),
        }?;
        if under.claimed_by.is_empty() {
            (!labels.claim_question.is_empty()).then_some((under, Click::Claim))
        } else {
            (clear_ready(&under) && !labels.clear_question.is_empty()).then_some((under, Click::Clear))
        }
    }

    unsafe fn claimable_under_cursor(hwnd: HWND) -> Option<(Incident, Click)> {
        let mut rect: RECT = zeroed();
        GetClientRect(hwnd, &mut rect);
        let mut at = zeroed();
        if GetCursorPos(&mut at) == 0 || ScreenToClient(hwnd, &mut at) == 0 {
            return None;
        }
        claimable_at(&ui(), at.x, rect.right - rect.left)
    }

    /// A click on an unclaimed alarm: ask, then claim it.
    unsafe fn ask_to_claim(hwnd: HWND) {
        let Some((alarm, click)) = claimable_under_cursor(hwnd) else { return };
        if CLAIM_OPEN.swap(true, Ordering::SeqCst) {
            return;
        }
        let labels = ui().display.labels.clone();
        let asked = if click == Click::Claim { &labels.claim_question } else { &labels.clear_question };
        let question = wide(&format!("{}\n\n{}", alarm.title.trim(), asked));
        let title = wide(if labels.claim_title.is_empty() { &labels.alarm } else { &labels.claim_title });
        let answer = MessageBoxW(
            hwnd,
            question.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND,
        );
        CLAIM_OPEN.store(false, Ordering::SeqCst);
        if answer == IDYES {
            send_claim(alarm.id, if click == Click::Claim { "claim" } else { "clear" });
        }
    }

    // ---- sounds ------------------------------------------------------------------
    //
    // The admin can give each kind of message a sound: a Windows sound by its alias (it follows
    // the sound scheme of the computer and its volume) or an uploaded WAV file, which is fetched
    // once and kept in %LOCALAPPDATA%\<APP>\sounds under its hash.

    /// Most urgent first; only one sound plays per update.
    const SOUND_ORDER: [&str; 5] = ["alarm", "error", "warning", "info", "resolved"];

    fn sound_file(kind: &str, hash: &str) -> Option<PathBuf> {
        let safe = |s: &str| !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric());
        if !safe(kind) || !safe(hash) {
            return None;
        }
        let base = env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(base).join(APP).join("sounds").join(format!("{kind}-{hash}.wav")))
    }

    /// Downloads uploaded sound files that are not cached yet. Runs on the network thread.
    fn fetch_sounds(agent: &reqwest::blocking::Client, cfg: &Config, sounds: &HashMap<String, String>) {
        for (kind, value) in sounds {
            let Some(hash) = value.strip_prefix("file:") else { continue };
            let Some(path) = sound_file(kind, hash) else { continue };
            if path.exists() {
                continue;
            }
            let url = format!("{}/api/sounds/{kind}", cfg.server_url.trim().trim_end_matches('/'));
            let data = agent
                .get(&url)
                .bearer_auth(cfg.client_token.trim())
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.bytes());
            match data {
                Ok(bytes) if bytes.len() <= 1_000_000 && bytes.starts_with(b"RIFF") => {
                    if let Some(dir) = path.parent() {
                        // Older files of this kind are no longer needed.
                        if let Ok(entries) = fs::read_dir(dir) {
                            for e in entries.flatten() {
                                if e.file_name().to_string_lossy().starts_with(&format!("{kind}-")) {
                                    let _ = fs::remove_file(e.path());
                                }
                            }
                        }
                        let _ = fs::create_dir_all(dir);
                    }
                    match fs::write(&path, &bytes) {
                        Ok(()) => log(&format!("sound for {kind} downloaded")),
                        Err(e) => log(&format!("sound for {kind}: cannot save: {e}")),
                    }
                }
                Ok(_) => log(&format!("sound for {kind}: not a WAV file")),
                Err(e) => log(&format!("sound for {kind}: download failed: {e}")),
            }
        }
    }

    /// Plays without waiting; never falls back to the default beep.
    unsafe fn play_sound(kind: &str, value: &str) {
        const SND_ASYNC: u32 = 0x0001;
        const SND_NODEFAULT: u32 = 0x0002;
        const SND_ALIAS: u32 = 0x0001_0000;
        const SND_FILENAME: u32 = 0x0002_0000;
        let played = if let Some(alias) = value.strip_prefix("alias:") {
            let name = wide(alias);
            PlaySoundW(name.as_ptr(), null_mut(), SND_ALIAS | SND_ASYNC | SND_NODEFAULT) != 0
        } else if let Some(path) = value.strip_prefix("file:").and_then(|hash| sound_file(kind, hash)) {
            let name: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
            path.exists() && PlaySoundW(name.as_ptr(), null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT) != 0
        } else {
            false
        };
        if !played {
            log(&format!("sound for {kind} could not be played ({value})"));
        }
    }

    // ---- bars ------------------------------------------------------------------

    unsafe extern "system" fn enum_monitor(monitor: HMONITOR, _hdc: HDC, _rect: *mut RECT, param: LPARAM) -> i32 {
        let list = &mut *(param as *mut Vec<(RECT, bool)>);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) != 0 {
            list.push((info.rcMonitor, (info.dwFlags & 1) != 0));
        }
        1
    }

    unsafe fn appbar_data(hwnd: HWND, at_top: bool) -> APPBARDATA {
        APPBARDATA {
            cbSize: size_of::<APPBARDATA>() as u32,
            hWnd: hwnd,
            uCallbackMessage: APPBAR_MESSAGE,
            uEdge: if at_top { ABE_TOP } else { ABE_BOTTOM },
            rc: RECT { left: 0, top: 0, right: 0, bottom: 0 },
            lParam: 0,
        }
    }

    unsafe fn remove_bars() {
        let bars: Vec<Bar> = std::mem::take(&mut ui().bars);
        for bar in bars {
            let hwnd = bar.hwnd as HWND;
            if bar.registered {
                let mut data = appbar_data(hwnd, bar.at_top);
                SHAppBarMessage(ABM_REMOVE, &mut data);
            }
            DestroyWindow(hwnd);
        }
    }

    /// (Re)creates one hidden bar window per monitor. Called at start and on display changes.
    unsafe fn build_bars() {
        remove_bars();
        let mut monitors: Vec<(RECT, bool)> = Vec::new();
        EnumDisplayMonitors(null_mut(), null(), Some(enum_monitor), &mut monitors as *mut _ as LPARAM);
        let class = wide(APP);
        let instance = GetModuleHandleW(null());
        let mut bars = Vec::new();
        for (bounds, primary) in monitors {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                bounds.left,
                bounds.top,
                100,
                44,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if !hwnd.is_null() {
                bars.push(Bar {
                    hwnd: hwnd as usize,
                    bounds,
                    primary,
                    registered: false,
                    height: 0,
                    at_top: false,
                    suppressed: false,
                    flips: 0,
                });
            }
        }
        log(&format!("{} monitor(s)", bars.len()));
        ui().bars = bars;
        layout(true);
    }

    unsafe fn layout(force: bool) {
        if IN_LAYOUT.swap(true, Ordering::SeqCst) {
            return;
        }
        layout_inner(force);
        IN_LAYOUT.store(false, Ordering::SeqCst);
    }

    /// An active silent alarm is never hidden: not by rotation, full-screen windows or Remote Desktop.
    fn alarm_active(ui: &Ui) -> bool {
        ui.incidents.iter().any(|i| i.status == "active" && i.severity == "alarm")
    }

    /// What the bar shows now: (fixed alarm part on the left, main part). Active alarms keep the
    /// left 40 % while other messages rotate on the right; alone they fill the whole bar.
    fn shown(ui: &Ui) -> (Option<Incident>, Option<Incident>) {
        let (alarms, others): (Vec<&Incident>, Vec<&Incident>) =
            ui.incidents.iter().partition(|i| i.status == "active" && i.severity == "alarm");
        let pick = |list: &[&Incident]| (!list.is_empty()).then(|| list[ui.index % list.len()].clone());
        match (alarms.is_empty(), others.is_empty()) {
            (false, false) => (pick(&alarms), pick(&others)),
            (false, true) => (None, pick(&alarms)),
            _ => (None, pick(&others)),
        }
    }

    unsafe fn layout_inner(force: bool) {
        let (bars, show, display, big, alarm) = {
            let ui = ui();
            let big = ui.emphasized_until.is_some_and(|until| Instant::now() < until);
            (ui.bars.clone(), !ui.incidents.is_empty(), ui.display.clone(), big, alarm_active(&ui))
        };
        let at_top = display.position != "bottom";
        let logical = if big { display.initial_height_px } else { display.height_px };
        let mut updates = Vec::new();
        for bar in bars {
            let hwnd = bar.hwnd as HWND;
            if !(show && (!bar.suppressed || alarm) && (display.all_monitors || bar.primary)) {
                if bar.registered {
                    let mut data = appbar_data(hwnd, bar.at_top);
                    SHAppBarMessage(ABM_REMOVE, &mut data);
                }
                ShowWindow(hwnd, SW_HIDE);
                updates.push((bar.hwnd, false, 0, at_top));
                continue;
            }
            // Per-monitor DPI: the configured height is in 96-dpi pixels.
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let height = logical * dpi / 96;
            let mut registered = bar.registered;
            if registered && bar.at_top != at_top {
                let mut old = appbar_data(hwnd, bar.at_top);
                SHAppBarMessage(ABM_REMOVE, &mut old);
                registered = false;
            }
            if !registered {
                let mut data = appbar_data(hwnd, at_top);
                registered = SHAppBarMessage(ABM_NEW, &mut data) != 0;
            }
            if registered && (force || !bar.registered || bar.height != height || bar.at_top != at_top) {
                let mut data = appbar_data(hwnd, at_top);
                data.rc = bar.bounds;
                SHAppBarMessage(ABM_QUERYPOS, &mut data);
                if at_top {
                    data.rc.bottom = data.rc.top + height;
                } else {
                    data.rc.top = data.rc.bottom - height;
                }
                SHAppBarMessage(ABM_SETPOS, &mut data);
                SetWindowPos(
                    hwnd,
                    topmost(),
                    data.rc.left,
                    data.rc.top,
                    data.rc.right - data.rc.left,
                    data.rc.bottom - data.rc.top,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(hwnd, null(), 0);
            }
            updates.push((bar.hwnd, registered, height, at_top));
        }
        let mut ui = ui();
        for (hwnd, registered, height, at_top) in updates {
            if let Some(bar) = ui.bars.iter_mut().find(|b| b.hwnd == hwnd) {
                bar.registered = registered;
                bar.height = height;
                bar.at_top = at_top;
            }
        }
    }

    unsafe fn redraw() {
        let bars = ui().bars.clone();
        for bar in bars {
            InvalidateRect(bar.hwnd as HWND, null(), 0);
        }
    }

    /// Z-order only, for our own windows: keeps the bar readable above full-screen
    /// windows such as a remote-desktop session, without touching that window.
    unsafe fn raise(order: HWND) {
        let bars = ui().bars.clone();
        for bar in bars.iter().filter(|b| b.registered) {
            SetWindowPos(bar.hwnd as HWND, order, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    // ---- optional: remote-desktop windows -------------------------------------------
    //
    // Off by default. When the admin enables it, a classic Remote Desktop client
    // (mstsc.exe) that is in full screen on exactly one monitor carrying a bar is asked
    // to leave full screen and is fitted into the free area below/above the bar, so the
    // session is not covered. When the last message is gone it is sent back to full
    // screen, unless the user has moved it meanwhile. Sessions spanning several monitors
    // and all other applications are never touched.

    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_RESTORE: WPARAM = 0xF120;
    const SC_MAXIMIZE: WPARAM = 0xF030;

    struct Moved {
        /// Rectangle we gave the window; None while we wait for it to leave full screen.
        applied: Option<RECT>,
        attempts: u8,
    }
    static MOVED: OnceLock<Mutex<HashMap<usize, Moved>>> = OnceLock::new();
    /// Diagnostics: last reported option state and the windows already described in the log.
    static RDP_STATE: Mutex<Option<bool>> = Mutex::new(None);
    static RDP_SEEN: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

    unsafe fn class_name(hwnd: HWND) -> String {
        let mut class = [0u16; 128];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&class[..len])
    }

    fn same_rect(a: &RECT, b: &RECT) -> bool {
        a.left == b.left && a.top == b.top && a.right == b.right && a.bottom == b.bottom
    }
    fn show_rect(r: &RECT) -> String {
        format!("{},{} {}x{}", r.left, r.top, r.right - r.left, r.bottom - r.top)
    }

    unsafe extern "system" fn collect_window(hwnd: HWND, param: LPARAM) -> i32 {
        let list = &mut *(param as *mut Vec<usize>);
        if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
            list.push(hwnd as usize);
        }
        1
    }

    /// Windows already described in the log as overlays (diagnostics, once each).
    static OVERLAY_SEEN: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

    /// The file name of the process that owns `hwnd`, for example `mstsc.exe`.
    unsafe fn process_name(hwnd: HWND) -> Option<String> {
        let mut pid = 0u32;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == 0 {
            return None;
        }
        let process = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut size) != 0;
        CloseHandle(process);
        ok.then(|| {
            String::from_utf16_lossy(&path[..size as usize]).rsplit(['\\', '/']).next().unwrap_or("").to_string()
        })
    }

    /// Why a window that lies over `at` only overlays the screen instead of showing content
    /// there, or None for a normal window. Such windows are the coloured frame Teams and other
    /// tools draw around a shared screen, recording frames and similar: always on top, as large
    /// as the monitor, but see-through and not meant to be used. They must not count as the
    /// window in front, or a Remote Desktop session would no longer hide the bar while it is
    /// shared.
    unsafe fn overlay_reason(hwnd: HWND, rect: &RECT, at: &Point) -> Option<&'static str> {
        let ex = GetWindowLongW(hwnd, -20) as u32; // GWL_EXSTYLE
        if ex & 0x20 != 0 {
            return Some("click-through"); // WS_EX_TRANSPARENT
        }
        // A window shaped like a frame: its region leaves out the point.
        let region = CreateRectRgn(0, 0, 0, 0);
        if !region.is_null() {
            let shaped = GetWindowRgn(hwnd, region) > 1; // SIMPLEREGION or COMPLEXREGION
            let inside = !shaped || PtInRegion(region, at.x - rect.left, at.y - rect.top) != 0;
            DeleteObject(region);
            if !inside {
                return Some("shaped");
            }
        }
        if ex & 0x80000 != 0 {
            // WS_EX_LAYERED
            let (mut key, mut alpha, mut flags) = (0u32, 255u8, 0u32);
            if GetLayeredWindowAttributes(hwnd, &mut key, &mut alpha, &mut flags) != 0 && flags & 2 != 0 && alpha == 0 {
                return Some("invisible"); // LWA_ALPHA with alpha 0
            }
            // Always on top and see-through, but not the window being worked in.
            if ex & 0x8 != 0 && hwnd != GetForegroundWindow() {
                return Some("layered on top"); // WS_EX_TOPMOST
            }
        }
        None
    }

    /// The frontmost window in `windows` (front to back) that covers `at`, leaving out `ours`,
    /// windows that are hidden by the desktop window manager (cloaked apps) and windows that
    /// only overlay the screen (see `overlay_reason`).
    unsafe fn front_window_at(windows: &[usize], ours: &[usize], at: &Point) -> HWND {
        for &id in windows {
            if ours.contains(&id) {
                continue;
            }
            let hwnd = id as HWND;
            let mut cloaked = 0u32;
            // DWMWA_CLOAKED
            if DwmGetWindowAttribute(hwnd, 14, &mut cloaked as *mut u32 as *mut c_void, 4) == 0 && cloaked != 0 {
                continue;
            }
            let mut r: RECT = zeroed();
            if GetWindowRect(hwnd, &mut r) == 0 || at.x < r.left || at.x >= r.right || at.y < r.top || at.y >= r.bottom
            {
                continue;
            }
            if let Some(reason) = overlay_reason(hwnd, &r, at) {
                let mut seen =
                    OVERLAY_SEEN.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|p| p.into_inner());
                if seen.insert(id) {
                    log(&format!(
                        "remote desktop: ignoring overlay window class={} process={} at {} ({reason})",
                        class_name(hwnd),
                        process_name(hwnd).unwrap_or_else(|| "?".into()),
                        show_rect(&r)
                    ));
                }
                continue;
            }
            return hwnd;
        }
        null_mut()
    }

    /// True only for the main window of the classic Remote Desktop client.
    unsafe fn is_remote_desktop(hwnd: HWND) -> bool {
        class_name(hwnd) == "TscShellContainerClass"
            && process_name(hwnd).is_some_and(|name| name.eq_ignore_ascii_case("mstsc.exe"))
    }

    unsafe fn remote_desktop_windows() {
        let (enabled, monitors) = {
            let ui = ui();
            let enabled = ui.display.rdp_mode == "windowed" && !ui.incidents.is_empty();
            (enabled, ui.bars.iter().filter(|b| b.registered).map(|b| b.bounds).collect::<Vec<_>>())
        };
        {
            let mut last = RDP_STATE.lock().unwrap_or_else(|p| p.into_inner());
            if *last != Some(enabled) {
                *last = Some(enabled);
                let option = ui().display.rdp_mode == "windowed";
                log(&format!(
                    "remote desktop: option {}, {} bar(s) active -> {}",
                    if option { "on" } else { "off" },
                    monitors.len(),
                    if enabled { "watching" } else { "idle" }
                ));
            }
        }
        let mut moved = MOVED.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|p| p.into_inner());
        if !enabled {
            for (id, entry) in moved.drain() {
                let hwnd = id as HWND;
                let mut now: RECT = zeroed();
                let Some(applied) = entry.applied else { continue };
                if IsWindow(hwnd) != 0 && GetWindowRect(hwnd, &mut now) != 0 && same_rect(&now, &applied) {
                    log("remote desktop: returning window to full screen");
                    PostMessageW(hwnd, WM_SYSCOMMAND, SC_MAXIMIZE, 0);
                }
            }
            return;
        }
        let mut windows: Vec<usize> = Vec::new();
        EnumWindows(Some(collect_window), &mut windows as *mut _ as LPARAM);
        for id in windows {
            let hwnd = id as HWND;
            let candidate = moved.contains_key(&id) || is_remote_desktop(hwnd);
            {
                // Describe every Remote Desktop window once, also the ones we leave alone.
                let class = class_name(hwnd);
                let mut seen =
                    RDP_SEEN.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(|p| p.into_inner());
                if class.starts_with("Tsc") && seen.insert(id) {
                    let mut r: RECT = zeroed();
                    GetWindowRect(hwnd, &mut r);
                    let mut mi: MONITORINFO = zeroed();
                    mi.cbSize = size_of::<MONITORINFO>() as u32;
                    let on = MonitorFromWindow(hwnd, 2);
                    let monitor = if !on.is_null() && GetMonitorInfoW(on, &mut mi) != 0 {
                        show_rect(&mi.rcMonitor)
                    } else {
                        "?".into()
                    };
                    log(&format!(
                        "remote desktop: window class={class} mstsc={candidate} at {} on monitor {monitor}",
                        show_rect(&r)
                    ));
                }
            }
            if !candidate {
                continue;
            }
            let mut rect: RECT = zeroed();
            let mut info: MONITORINFO = zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            let monitor = MonitorFromWindow(hwnd, 2); // MONITOR_DEFAULTTONEAREST
            if GetWindowRect(hwnd, &mut rect) == 0 || monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                continue;
            }
            if !monitors.iter().any(|m| same_rect(m, &info.rcMonitor)) {
                continue;
            }
            if same_rect(&rect, &info.rcMonitor) {
                // Full screen on exactly this monitor: ask it to become a normal window.
                let entry = moved.entry(id).or_insert(Moved { applied: None, attempts: 0 });
                entry.applied = None;
                if entry.attempts < 3 {
                    entry.attempts += 1;
                    log(&format!(
                        "remote desktop: full screen at {} - asking it to leave (try {})",
                        show_rect(&rect),
                        entry.attempts
                    ));
                    PostMessageW(hwnd, WM_SYSCOMMAND, SC_RESTORE, 0);
                } else if entry.attempts == 3 {
                    entry.attempts = 4;
                    log("remote desktop: window stayed in full screen, leaving it alone");
                }
                continue;
            }
            let Some(entry) = moved.get_mut(&id) else { continue };
            let work = info.rcWork;
            let ours = entry.applied.is_some_and(|applied| same_rect(&applied, &rect));
            let fits = entry.applied.is_some() && rect.top >= work.top && rect.bottom <= work.bottom;
            if entry.applied.is_none() || (ours && !fits) {
                // Just left full screen, or the bar changed height: use the free area.
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    work.left,
                    work.top,
                    work.right - work.left,
                    work.bottom - work.top,
                    0x0014,
                ); // NOZORDER | NOACTIVATE
                let mut after: RECT = zeroed();
                GetWindowRect(hwnd, &mut after);
                log(&format!("remote desktop: fitted window into {} (now {})", show_rect(&work), show_rect(&after)));
                entry.applied = Some(after);
                entry.attempts = 0;
            }
        }
        moved.retain(|id, _| IsWindow(*id as HWND) != 0);
    }

    /// Mode "hide": a Remote Desktop window that is in front and fills a monitor (full screen,
    /// maximised, or one monitor of a multi-monitor session) hides our bar on that monitor,
    /// because the client installed on the session host shows the message inside the session.
    /// Read-only towards the other window. Changes need two checks in a row (no flicker).
    unsafe fn remote_desktop_monitors() {
        let hide = ui().display.rdp_mode == "hide";
        let bars = ui().bars.clone();
        let mut changes: Vec<(usize, bool)> = Vec::new();
        let mut counts: Vec<(usize, u8)> = Vec::new();
        // Top-level windows from front to back. Our own bars are skipped: during an alarm they
        // are pushed above full-screen windows, and asking "which window is at this point"
        // would then answer with the bar itself and never with the Remote Desktop window.
        let mut windows: Vec<usize> = Vec::new();
        if hide {
            EnumWindows(Some(collect_window), &mut windows as *mut _ as LPARAM);
        }
        let ours: Vec<usize> = bars.iter().map(|b| b.hwnd).collect();
        for bar in &bars {
            let covered = hide && {
                let b = bar.bounds;
                let centre = Point { x: b.left + (b.right - b.left) / 2, y: b.top + (b.bottom - b.top) / 2 };
                let front = front_window_at(&windows, &ours, &centre);
                let mut rect: RECT = zeroed();
                !front.is_null()
                    && is_remote_desktop(front)
                    && GetWindowRect(front, &mut rect) != 0
                    && (IsZoomed(front) != 0
                        || (rect.left <= b.left
                            && rect.top <= b.top
                            && rect.right >= b.right
                            && rect.bottom >= b.bottom))
            };
            if covered == bar.suppressed {
                if bar.flips != 0 {
                    counts.push((bar.hwnd, 0));
                }
            } else if bar.flips >= 1 || !hide {
                changes.push((bar.hwnd, covered));
                log(&format!(
                    "remote desktop: {} bar on monitor {}",
                    if covered { "hiding" } else { "showing" },
                    show_rect(&bar.bounds)
                ));
            } else {
                counts.push((bar.hwnd, bar.flips + 1));
            }
        }
        if changes.is_empty() && counts.is_empty() {
            return;
        }
        {
            let mut ui = ui();
            for bar in ui.bars.iter_mut() {
                if let Some((_, value)) = changes.iter().find(|(h, _)| *h == bar.hwnd) {
                    bar.suppressed = *value;
                    bar.flips = 0;
                } else if let Some((_, n)) = counts.iter().find(|(h, _)| *h == bar.hwnd) {
                    bar.flips = *n;
                }
            }
        }
        if !changes.is_empty() {
            layout(true);
        }
    }

    unsafe fn apply_state() {
        let Some(mut next) = PENDING.get().expect("pending").lock().ok().and_then(|mut p| p.take()) else { return };
        let arrived = Instant::now();
        for i in &mut next.incidents {
            i.clear_at = i.clear_in.map(|s| arrived + Duration::from_secs(s));
        }
        let display = next.display.normalized();
        set_hotkey(next.alarm.as_ref().map(|a| a.hotkey.as_str()).filter(|h| !h.is_empty()));
        DOUBLE_PRESS.store(next.alarm.as_ref().is_some_and(|a| a.double_press), Ordering::Relaxed);
        let sound = {
            let mut ui = ui();
            let started = ui.started;
            let known: HashSet<&str> =
                ui.incidents.iter().filter(|i| i.status == "active").map(|i| i.id.as_str()).collect();
            let fresh = next.incidents.iter().any(|i| i.status == "active" && !known.contains(i.id.as_str()));
            // One sound per update, for the most urgent kind that is new: a message that appeared,
            // or an all-clear for one that was on screen.
            let mut new_kinds: Vec<&str> = next
                .incidents
                .iter()
                .filter(|i| i.status == "active" && !known.contains(i.id.as_str()))
                .map(|i| i.severity.as_str())
                .collect();
            if next.incidents.iter().any(|i| i.status == "resolved" && known.contains(i.id.as_str())) {
                new_kinds.push("resolved");
            }
            let sound = if started {
                SOUND_ORDER
                    .iter()
                    .find(|k| new_kinds.contains(k))
                    .and_then(|k| display.sounds.get(*k).map(|v| (k.to_string(), v.clone())))
            } else {
                None
            };
            drop(known);
            ui.started = true;
            if fresh && display.initial_seconds > 0 {
                ui.emphasized_until = Some(Instant::now() + Duration::from_secs(display.initial_seconds));
                ui.index = 0;
            }
            if next.incidents.is_empty() {
                ui.emphasized_until = None;
            }
            if ui.index >= next.incidents.len() {
                ui.index = 0;
            }
            ui.incidents = next.incidents;
            ui.display = display;
            sync_offline(&mut ui);
            sound
        };
        layout(false);
        redraw();
        if let Some((kind, value)) = sound {
            play_sound(&kind, &value);
        }
    }

    unsafe fn tick() {
        let (relayout, rotate, keep_on_top) = {
            let mut ui = ui();
            let mut relayout = false;
            let mut rotate = false;
            if ui.emphasized_until.is_some_and(|until| Instant::now() >= until) {
                ui.emphasized_until = None;
                relayout = true;
            }
            if sync_offline(&mut ui) {
                relayout = true;
                rotate = true;
            }
            let ready = ui.incidents.iter().filter(|i| clear_ready(i)).count();
            if ready != ui.clear_ready {
                ui.clear_ready = ready;
                rotate = true; // redraw: the all-clear hint appears
            }
            if ui.last_rotation.elapsed() >= Duration::from_secs(7) {
                if ui.incidents.len() > 1 {
                    // A running counter: each part of a split bar picks from its own list with it.
                    ui.index = ui.index.wrapping_add(1);
                    rotate = true;
                }
                ui.last_rotation = Instant::now();
            }
            (relayout, rotate, (ui.display.over_fullscreen || alarm_active(&ui)) && !ui.incidents.is_empty())
        };
        // Cheap when nothing changed; also re-registers bars after a display or shell change.
        let _ = relayout;
        layout(false);
        if rotate {
            redraw();
        }
        if keep_on_top {
            raise(topmost());
        }
        remote_desktop_windows();
        remote_desktop_monitors();
    }

    unsafe fn paint(hwnd: HWND) {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut rect: RECT = zeroed();
        GetClientRect(hwnd, &mut rect);
        let (left, main, labels) = {
            let ui = ui();
            let (left, main) = shown(&ui);
            (left, main, ui.display.labels.clone())
        };
        if let Some(alarm) = left {
            let split = rect.left + (rect.right - rect.left) * 2 / 5;
            paint_part(hdc, RECT { right: split, ..rect }, &alarm, &labels);
            rect.left = split;
        }
        if let Some(i) = main {
            paint_part(hdc, rect, &i, &labels);
        }
        EndPaint(hwnd, &ps);
    }

    /// One message in its colour, with label, title and text, centred in `rect`.
    unsafe fn paint_part(hdc: HDC, mut rect: RECT, i: &Incident, labels: &Labels) {
        // COLORREF is 0x00BBGGRR.
        let alarm = i.status == "active" && i.severity == "alarm";
        let (color, label) = if i.status == "resolved" && i.severity == "alarm" && !labels.all_clear.is_empty() {
            (0x004F7D2C, &labels.all_clear)
        } else if i.status == "resolved" {
            (0x004F7D2C, &labels.resolved)
        } else if alarm && !i.claimed_by.is_empty() {
            // Someone is on it: calmer violet.
            (0x006E3D5A, &labels.alarm)
        } else if i.severity == "alarm" {
            (0x008E2C6B, &labels.alarm)
        } else if i.severity == "warning" {
            (0x00048AC9, &labels.warning)
        } else if i.severity == "info" {
            (0x00B36F2F, &labels.info)
        } else {
            (0x002C36C0, &labels.error)
        };
        let brush = CreateSolidBrush(color);
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
        SetTextColor(hdc, 0x00FFFFFF);
        SetBkMode(hdc, TRANSPARENT as i32);

        let mut line = String::new();
        if !label.trim().is_empty() {
            line.push_str(label.trim());
            line.push_str(": ");
        }
        line.push_str(i.title.trim());
        let message: String = i.message.split_whitespace().collect::<Vec<_>>().join(" ");
        if alarm && !i.claimed_by.is_empty() && !labels.claimed.is_empty() {
            // Who is on it comes first: the rest may be cut off on a narrow bar.
            line = format!("{}  \u{00B7}  {}", labels.claimed.replace("{user}", i.claimed_by.trim()), line);
            if clear_ready(i) && !labels.clear_hint.is_empty() {
                line.push_str("  \u{00B7}  ");
                line.push_str(labels.clear_hint.trim());
            }
        } else if alarm && !labels.claim_hint.is_empty() {
            line.push_str("  \u{00B7}  ");
            line.push_str(labels.claim_hint.trim());
        }
        if !message.is_empty() && message != i.title.trim() {
            line.push_str("  \u{2013}  ");
            line.push_str(&message);
        }
        let text = wide(&line);

        let height = rect.bottom - rect.top;
        let mut font: LOGFONTW = zeroed();
        font.lfHeight = -font_px(height);
        font.lfWeight = 600;
        font.lfQuality = 5; // CLEARTYPE_QUALITY
        for (dst, src) in font.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
            *dst = src;
        }
        let hfont = CreateFontIndirectW(&font);
        let previous = if hfont.is_null() { null_mut() } else { SelectObject(hdc, hfont) };
        if i.dismissible {
            // A darker part at the right end, like a button.
            let mut button = RECT { left: rect.right - dismiss_width(labels, height, rect.right - rect.left), ..rect };
            let darker = (0..3).fold(0, |c, n| c | (((color >> (8 * n)) & 0xFF) * 3 / 4) << (8 * n));
            let brush = CreateSolidBrush(darker);
            FillRect(hdc, &button, brush);
            DeleteObject(brush);
            rect.right = button.left;
            let inner = (height / 6).min((button.right - button.left) / 8);
            button.left += inner;
            button.right -= inner;
            let text = wide(&dismiss_text(labels));
            DrawTextW(
                hdc,
                text.as_ptr(),
                -1,
                &mut button,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
        }
        let pad = height / 3;
        rect.left += pad;
        rect.right -= pad;
        DrawTextW(
            hdc,
            text.as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        if !hfont.is_null() {
            SelectObject(hdc, previous);
            DeleteObject(hfont);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        let is_controller = UI.get().is_some_and(|_| ui().controller == hwnd as usize);
        match msg {
            UPDATE_MESSAGE if is_controller => {
                apply_state();
                0
            }
            WM_LBUTTONUP => {
                if dismiss_under_cursor(hwnd) {
                    dismiss_offline();
                } else {
                    ask_to_claim(hwnd);
                }
                0
            }
            WM_SETCURSOR
                if (lp & 0xFFFF) as u32 == HTCLIENT
                    && (dismiss_under_cursor(hwnd) || claimable_under_cursor(hwnd).is_some()) =>
            {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                1
            }
            WM_HOTKEY if is_controller && wp == HOTKEY_ID as WPARAM => {
                hotkey_pressed();
                0
            }
            WM_TIMER if is_controller => {
                tick();
                0
            }
            WM_DISPLAYCHANGE if is_controller => {
                // Monitor added/removed or resolution changed: start from a clean slate.
                build_bars();
                0
            }
            _ if is_controller && msg != 0 && msg == TASKBAR_CREATED.load(Ordering::Relaxed) => {
                log("shell restarted, registering bars again");
                build_bars();
                0
            }
            APPBAR_MESSAGE => {
                if wp == ABN_POSCHANGED {
                    layout(true);
                } else if wp == ABN_FULLSCREENAPP && !ui().display.over_fullscreen && !alarm_active(&ui()) {
                    // Classic appbar etiquette when the admin prefers not to cover full-screen apps.
                    raise(if lp != 0 { bottom() } else { topmost() });
                }
                0
            }
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ENDSESSION if is_controller => {
                if wp != 0 {
                    let reason = session::end_reason(lp);
                    say_goodbye(if reason.is_empty() { "client closes" } else { reason }, reason);
                    remove_bars();
                }
                0
            }
            WM_POWERBROADCAST if is_controller && wp == PBT_APMSUSPEND => {
                say_goodbye("going to sleep", session::SLEEP);
                1
            }
            WM_POWERBROADCAST if is_controller && (wp == PBT_APMRESUMEAUTOMATIC || wp == PBT_APMRESUMESUSPEND) => {
                SIGNED_OFF.store(false, Ordering::Relaxed);
                1
            }
            WM_CLOSE if is_controller => {
                remove_bars();
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY if is_controller => {
                KillTimer(hwnd, TIMER_ID);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    pub fn main() {
        // Diagnostics for the admin: which Entra identity this session would send.
        let args: Vec<String> = env::args().collect();
        if args.get(1).map(String::as_str) == Some("--entra-test") {
            entra_test(args.get(2).map(String::as_str).unwrap_or(""));
            return;
        }
        unsafe {
            // One instance per session.
            let name = wide(&format!("Local\\{APP}Client"));
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            if mutex.is_null() || GetLastError() == 183 {
                return;
            }
            // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
            SetProcessDpiAwarenessContext(-4);
        }
        log(&format!("{APP} client {VERSION} starting"));
        let saved_display = offline_start();
        let cfg = wait_for_config();
        let _ = PENDING.set(Mutex::new(None));
        unsafe {
            let class = wide(APP);
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wndproc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class.as_ptr(),
            };
            if RegisterClassW(&wc) == 0 {
                log("RegisterClassW failed");
                return;
            }
            // Hidden top-level window: owns the timer and receives display-change broadcasts.
            let controller = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if controller.is_null() {
                log("CreateWindowExW failed");
                return;
            }
            let _ = UI.set(Mutex::new(Ui {
                controller: controller as usize,
                incidents: Vec::new(),
                index: 0,
                // Until the first answer: the look kept in offline.json, if any.
                display: saved_display.unwrap_or_default(),
                bars: Vec::new(),
                emphasized_until: None,
                clear_ready: 0,
                last_rotation: Instant::now(),
                started: false,
            }));
            let taskbar_created = wide("TaskbarCreated");
            TASKBAR_CREATED.store(RegisterWindowMessageW(taskbar_created.as_ptr()), Ordering::Relaxed);
            build_bars();
            let handle = controller as usize;
            thread::spawn(move || worker(handle, cfg));
            thread::spawn(offline_checker);
            SetTimer(controller, TIMER_ID, 1000, None);
            let mut message: MSG = zeroed();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            remove_bars();
        }
    }
}
