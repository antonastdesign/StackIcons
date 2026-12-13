use crate::config::{AppConfig, StackProfile};
use anyhow::{Context, Result};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, ShellExecuteW, ShellLink,
    KNOWN_FOLDER_FLAG,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn to_wide_str(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_wide_path(p: &Path) -> Vec<u16> {
    p.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Возвращает путь к папке Рабочего стола текущего пользователя
pub fn get_desktop_dir() -> Result<PathBuf> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let pwstr = SHGetKnownFolderPath(&FOLDERID_Desktop, KNOWN_FOLDER_FLAG(0), None)
            .context("Не удалось получить путь к Рабочему столу")?;
        let path_str = pwstr.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.0 as *const _));
        Ok(PathBuf::from(path_str))
    }
}

/// Очищает имя файла от запрещённых в Windows символов
pub fn sanitize_filename(name: &str) -> String {
    let invalid = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let cleaned: String = name
        .chars()
        .map(|c| if invalid.contains(&c) { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "Stack".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn shortcut_path_on_desktop(profile: &StackProfile) -> Result<PathBuf> {
    let desktop = get_desktop_dir()?;
    let file_name = format!("{}.lnk", sanitize_filename(&profile.name));
    Ok(desktop.join(file_name))
}

pub fn shortcut_path_in_dock_storage(profile: &StackProfile) -> PathBuf {
    let file_name = format!("{}.lnk", sanitize_filename(&profile.name));
    AppConfig::dock_storage_dir().join(file_name)
}

/// Создаёт или обновляет нативный 64-битный ярлык .lnk через IShellLinkW (без искажения x86)
pub fn create_or_update_shortcut(profile: &StackProfile, lnk_path: &Path) -> Result<()> {
    let exe_path = std::env::current_exe().context("Не удалось определить путь к .exe")?;
    let work_dir = AppConfig::exe_dir();

    if let Some(parent) = lnk_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        let shell_link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .context("Не удалось создать COM-объект ShellLink")?;

        let exe_wide = to_wide_path(&exe_path);
        shell_link
            .SetPath(PCWSTR(exe_wide.as_ptr()))
            .context("Ошибка SetPath")?;

        let args = format!("--stack \"{}\"", profile.id);
        let args_wide = to_wide_str(&args);
        shell_link
            .SetArguments(PCWSTR(args_wide.as_ptr()))
            .context("Ошибка SetArguments")?;

        let dir_wide = to_wide_path(&work_dir);
        shell_link
            .SetWorkingDirectory(PCWSTR(dir_wide.as_ptr()))
            .context("Ошибка SetWorkingDirectory")?;

        let desc_wide = to_wide_str(&format!("Стек: {}", profile.name));
        let _ = shell_link.SetDescription(PCWSTR(desc_wide.as_ptr()));

        let icon_target = profile.icon_path.as_deref().unwrap_or(&exe_path);
        let icon_wide = to_wide_path(icon_target);
        shell_link
            .SetIconLocation(PCWSTR(icon_wide.as_ptr()), profile.icon_index)
            .context("Ошибка SetIconLocation")?;

        let persist_file: IPersistFile = shell_link
            .cast()
            .context("Не удалось получить интерфейс IPersistFile")?;

        let lnk_wide = to_wide_path(lnk_path);
        persist_file
            .Save(PCWSTR(lnk_wide.as_ptr()), true)
            .context("Не удалось сохранить файл ярлыка .lnk")?;
    }

    Ok(())
}

/// Запускает файл, папку или ярлык стандартным способом Windows (64-bit ShellExecuteW)
pub fn launch_item(path: &Path) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let wide_path = to_wide_path(path);
        let open_verb = to_wide_str("open");
        ShellExecuteW(
            None,
            PCWSTR(open_verb.as_ptr()),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}
