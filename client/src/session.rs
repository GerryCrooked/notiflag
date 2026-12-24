//! What the client tells the server about its session: why it ends, and whether the computer is a
//! terminal server. The decisions are plain logic, tested on any system; only [`terminal_server`]
//! asks Windows.

/// `lParam` of WM_ENDSESSION: only this application is to close, for an update of its files.
const ENDSESSION_CLOSEAPP: u32 = 0x1;
/// `lParam` of WM_ENDSESSION: the user signs out. A set of flags, so it is tested, not compared.
const ENDSESSION_LOGOFF: u32 = 0x8000_0000;

/// Going to sleep, as sent with the goodbye.
pub const SLEEP: &str = "sleep";

/// Why the session ends, from the `lParam` of WM_ENDSESSION. Without either flag Windows shuts down
/// or restarts, which it does not tell apart. Empty: the client closes for an update, and nothing
/// is known about the session or the computer.
pub fn end_reason(lparam: isize) -> &'static str {
    let flags = lparam as u32;
    if flags & ENDSESSION_LOGOFF != 0 {
        "signout"
    } else if flags & ENDSESSION_CLOSEAPP != 0 {
        ""
    } else {
        "shutdown"
    }
}

/// Edition "Enterprise multi-session" of Windows 10 and 11, for Azure Virtual Desktop.
const PRODUCT_SERVERRDSH: u32 = 0xAF;

/// Whether many users work on this Windows at once. `terminal` and `single_user` are the product
/// suites of that name, `None` if Windows did not say. Every Windows with Remote Desktop has the
/// first one; the second one is missing only in application server mode, which is the role Remote
/// Desktop Session Host. A server that admins reach by Remote Desktop has both.
fn many_users(terminal: Option<bool>, single_user: Option<bool>, edition: u32) -> bool {
    edition == PRODUCT_SERVERRDSH || (terminal == Some(true) && single_user == Some(false))
}

#[cfg(windows)]
pub fn terminal_server() -> bool {
    use windows_sys::Win32::{
        Foundation::{GetLastError, ERROR_OLD_WIN_VERSION},
        System::SystemInformation::{
            GetProductInfo, VerSetConditionMask, VerifyVersionInfoW, OSVERSIONINFOEXW, VER_SUITENAME,
        },
    };
    const VER_AND: u8 = 6;
    const VER_SUITE_TERMINAL: u16 = 0x10;
    const VER_SUITE_SINGLEUSERTS: u16 = 0x100;
    let suite = |wanted: u16| unsafe {
        let mut version: OSVERSIONINFOEXW = std::mem::zeroed();
        version.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOEXW>() as u32;
        version.wSuiteMask = wanted;
        let mask = VerSetConditionMask(0, VER_SUITENAME, VER_AND);
        if VerifyVersionInfoW(&mut version, VER_SUITENAME, mask) != 0 {
            Some(true)
        } else {
            // This error means "no"; any other one that the question failed.
            (GetLastError() == ERROR_OLD_WIN_VERSION).then_some(false)
        }
    };
    let mut edition = 0;
    unsafe { GetProductInfo(10, 0, 0, 0, &mut edition) };
    many_users(suite(VER_SUITE_TERMINAL), suite(VER_SUITE_SINGLEUSERTS), edition)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_a_session_ends() {
        assert_eq!(end_reason(0), "shutdown");
        // As 64-bit Windows may hand it over: with and without the sign extended.
        assert_eq!(end_reason(0x8000_0000u32 as i32 as isize), "signout");
        assert_eq!(end_reason(0x8000_0000u32 as isize), "signout");
        // Forced (ENDSESSION_CRITICAL): the other flags still count.
        assert_eq!(end_reason(0x4000_0000), "shutdown");
        assert_eq!(end_reason(0xC000_0000u32 as isize), "signout");
        // An update of the client is neither.
        assert_eq!(end_reason(1), "");
        assert_eq!(end_reason(0x4000_0001), "");
    }

    #[test]
    fn which_windows_is_a_terminal_server() {
        let (yes, no) = (Some(true), Some(false));
        assert!(many_users(yes, no, 7), "Remote Desktop Session Host");
        assert!(!many_users(yes, yes, 7), "a server admins reach by Remote Desktop");
        assert!(!many_users(yes, yes, 48), "Windows 10 or 11");
        assert!(many_users(yes, yes, PRODUCT_SERVERRDSH), "Windows Enterprise multi-session");
        assert!(!many_users(no, no, 7) && !many_users(None, None, 7), "no Remote Desktop, no answer");
        assert!(!many_users(yes, None, 7), "a question that failed is not a no");
    }

    /// The pipeline runs on a Windows Server without the role, as does a developer's PC.
    #[cfg(windows)]
    #[test]
    fn this_windows_is_not_one() {
        assert!(!terminal_server());
    }
}
