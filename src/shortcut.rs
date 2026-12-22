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

pub fn shortcut_path_in_backup(profile: &StackProfile) -> PathBuf {
    let file_name = format!("{}.lnk", sanitize_filename(&profile.name));
    AppConfig::desktop_backup_dir().join(file_name)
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
/// Удаляет устаревшие .lnk-файлы этого стека (с тем же --stack <id>, но другим именем), чтобы не плодить дубликаты при переименовании
pub fn remove_outdated_stack_shortcuts(profile: &StackProfile) {
    let target_name = format!("{}.lnk", sanitize_filename(&profile.name));
    let id_marker = profile.id.clone();

    let mut dirs = Vec::new();
    if let Ok(desktop_sample) = shortcut_path_on_desktop(profile) {
        if let Some(parent) = desktop_sample.parent() {
            dirs.push(parent.to_path_buf());
        }
    }
    let storage_sample = shortcut_path_in_dock_storage(profile);
    if let Some(parent) = storage_sample.parent() {
        dirs.push(parent.to_path_buf());
    }

    let backup_sample = shortcut_path_in_backup(profile);
    if let Some(parent) = backup_sample.parent() {
        dirs.push(parent.to_path_buf());
    }

    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) != Some("lnk") {
                    continue;
                }
                if p.file_name().and_then(|n| n.to_str()) == Some(target_name.as_str()) {
                    continue;
                }
                // Читаем байты .lnk и проверяем, содержит ли ярлык аргумент --stack <id>
                if let Ok(bytes) = std::fs::read(&p) {
                    let wide_marker: Vec<u8> = id_marker
                        .encode_utf16()
                        .flat_map(|u| u.to_le_bytes())
                        .collect();
                    let ascii_marker = id_marker.as_bytes();
                    let matches_wide = bytes
                        .windows(wide_marker.len())
                        .any(|w| w == wide_marker.as_slice());
                    let matches_ascii =
                        bytes.windows(ascii_marker.len()).any(|w| w == ascii_marker);

                    if matches_wide || matches_ascii {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
    }
    notify_desktop_changed();
}
/// Уведомляет Проводник Windows об удалении/обновлении ярлыков на рабочем столе (аналог F5)
pub fn notify_desktop_changed() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}
