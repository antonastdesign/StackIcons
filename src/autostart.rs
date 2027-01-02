use anyhow::{Context, Result};
use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_RUN_NAME: &str = "StackIconsDock";

fn to_wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Получает актуальный системный путь к папке «Мои документы» (учитывает перенос на другой диск)
/// и автоматически создаёт структуру `Stack Icons\Icons`.
pub fn ensure_user_icons_dir() -> Option<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let pwstr = SHGetKnownFolderPath(&FOLDERID_Documents, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let docs_str = pwstr.to_string().ok()?;
        CoTaskMemFree(Some(pwstr.0 as *const _));

        let icons_dir = PathBuf::from(docs_str).join("Stack Icons").join("Icons");
        std::fs::create_dir_all(&icons_dir).ok()?;
        Some(icons_dir)
    }
}

/// Проверяет, включён ли автозапуск Дока в реестре Windows
pub fn is_dock_autostart_enabled() -> bool {
    unsafe {
        let subkey = to_wide_str(RUN_SUBKEY);
        let val_name = to_wide_str(APP_RUN_NAME);
        let mut hkey = HKEY::default();

        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let exists =
            RegQueryValueExW(hkey, PCWSTR(val_name.as_ptr()), None, None, None, None).is_ok();

        let _ = RegCloseKey(hkey);
        exists
    }
}

/// Включает или отключает автозапуск Дока (`stack_icons.exe --dock`) при входе в Windows
pub fn set_dock_autostart(enable: bool) -> Result<()> {
    unsafe {
        let subkey = to_wide_str(RUN_SUBKEY);
        let val_name = to_wide_str(APP_RUN_NAME);
        let mut hkey = HKEY::default();

        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .ok()
        .context("Не удалось открыть ветку автозагрузки в реестре")?;

        if enable {
            let exe = std::env::current_exe().context("Не удалось определить путь к .exe")?;
            let cmd = format!("\"{}\" --dock", exe.to_string_lossy());
            let cmd_wide = to_wide_str(&cmd);
            let byte_len = (cmd_wide.len() * 2) as u32;
            let bytes =
                std::slice::from_raw_parts(cmd_wide.as_ptr() as *const u8, byte_len as usize);

            let res = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes));
            let _ = RegCloseKey(hkey);
            res.ok()
                .context("Не удалось записать параметр автозапуска")?;
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
    Ok(())
}
const WATCHER_RUN_NAME: &str = "StackIconsWatcher";

/// Включает или отключает автозапуск фонового наблюдателя (`stack_icons.exe --desktop-watcher`)
pub fn set_watcher_autostart(enable: bool) -> Result<()> {
    unsafe {
        let subkey = to_wide_str(RUN_SUBKEY);
        let val_name = to_wide_str(WATCHER_RUN_NAME);
        let mut hkey = HKEY::default();

        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_WRITE,
            &mut hkey,
        )
        .ok()
        .context("Не удалось открыть ветку автозагрузки в реестре")?;

        if enable {
            let exe = std::env::current_exe().context("Не удалось определить путь к .exe")?;
            let cmd = format!("\"{}\" --desktop-watcher", exe.to_string_lossy());
            let cmd_wide = to_wide_str(&cmd);
            let byte_len = (cmd_wide.len() * 2) as u32;
            let bytes =
                std::slice::from_raw_parts(cmd_wide.as_ptr() as *const u8, byte_len as usize);

            let res = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes));
            let _ = RegCloseKey(hkey);
            res.ok()
                .context("Не удалось записать параметр автозапуска наблюдателя")?;
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
    }
    Ok(())
}
