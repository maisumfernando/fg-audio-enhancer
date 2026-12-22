//! O pouco que depende do sistema operacional.

/// Idioma do Windows, como "pt-BR".
pub fn idioma() -> String {
    #[cfg(windows)]
    unsafe {
        let mut b = [0u16; 85];
        let n = windows_sys::Win32::Globalization::GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32);
        if n > 1 {
            return String::from_utf16_lossy(&b[..n as usize - 1]);
        }
    }
    std::env::var("LANG").ok().and_then(|l| l.split('.').next().map(|s| s.replace('_', "-"))).filter(|s| s.len() >= 2 && s != "C").unwrap_or_else(|| "pt-BR".into())
}

pub fn mensagem(_t: &str, m: &str) {
    #[cfg(windows)]
    unsafe {
        let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), w(m).as_ptr(), w(_t).as_ptr(), 0x10);
    }
    #[cfg(not(windows))]
    eprintln!("{m}");
}

/// Impede o Windows de dormir enquanto há trabalho na fila.
pub fn acordado(_sim: bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::*;
        SetThreadExecutionState(if _sim { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
}
