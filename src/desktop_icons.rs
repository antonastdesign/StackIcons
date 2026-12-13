use crate::config::AppConfig;
use crate::shortcut::{
    create_or_update_shortcut, sanitize_filename, shortcut_path_in_dock_storage,
    shortcut_path_on_desktop,
};

use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
use windows::Win32::System::Memory::{
    VirtualAllocEx, VirtualFreeEx, MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};
use windows::Win32::UI::Controls::{
    LVIF_TEXT, LVITEMW, LVM_GETITEMCOUNT, LVM_GETITEMPOSITION, LVM_GETITEMTEXTW,
    LVM_SETITEMPOSITION,
};
use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowThreadProcessId, SendMessageW,
};

fn wide_literal(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Находит дескриптор SysListView32 рабочего стола Windows
unsafe fn find_desktop_listview() -> Option<HWND> {
    let progman_cls = wide_literal("Progman");
    let defview_cls = wide_literal("SHELLDLL_DefView");
    let listview_cls = wide_literal("SysListView32");

    let progman = FindWindowW(PCWSTR(progman_cls.as_ptr()), PCWSTR::null()).ok()?;
    if !progman.is_invalid() {
        if let Ok(def_view) =
            FindWindowExW(progman, None, PCWSTR(defview_cls.as_ptr()), PCWSTR::null())
        {
            if !def_view.is_invalid() {
                if let Ok(lv) = FindWindowExW(
                    def_view,
                    None,
                    PCWSTR(listview_cls.as_ptr()),
                    PCWSTR::null(),
                ) {
                    if !lv.is_invalid() {
                        return Some(lv);
                    }
                }
            }
        }
    }

    // Если активны живые обои или смена слайдов, SHELLDLL_DefView находится внутри WorkerW
    let mut found_lv = HWND::default();
    extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            let defview_cls = wide_literal("SHELLDLL_DefView");
            let listview_cls = wide_literal("SysListView32");
            if let Ok(def_view) =
                FindWindowExW(hwnd, None, PCWSTR(defview_cls.as_ptr()), PCWSTR::null())
            {
                if !def_view.is_invalid() {
                    if let Ok(lv) = FindWindowExW(
                        def_view,
                        None,
                        PCWSTR(listview_cls.as_ptr()),
                        PCWSTR::null(),
                    ) {
                        if !lv.is_invalid() {
                            *(lparam.0 as *mut HWND) = lv;
                            return BOOL(0);
                        }
                    }
                }
            }
            BOOL(1)
        }
    }

    let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found_lv as *mut _ as isize));
    if !found_lv.is_invalid() {
        Some(found_lv)
    } else {
        None
    }
}

/// Считывает координаты (x, y) всех иконок на рабочем столе (Имя иконки -> (x, y))
pub fn read_all_desktop_icon_positions() -> HashMap<String, (i32, i32)> {
    let mut map = HashMap::new();
    unsafe {
        let lv = match find_desktop_listview() {
            Some(h) => h,
            None => return map,
        };

        let count = SendMessageW(lv, LVM_GETITEMCOUNT, WPARAM(0), LPARAM(0)).0 as i32;
        if count <= 0 {
            return map;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(lv, Some(&mut pid));
        if pid == 0 {
            return map;
        }

        let h_proc = match OpenProcess(
            PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
            false,
            pid,
        ) {
            Ok(h) => h,
            Err(_) => return map,
        };

        let remote_mem =
            VirtualAllocEx(h_proc, None, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);

        if remote_mem.is_null() {
            let _ = windows::Win32::Foundation::CloseHandle(h_proc);
            return map;
        }

        let remote_point = remote_mem as *mut POINT;
        let remote_lvitem = (remote_mem as usize + 64) as *mut LVITEMW;
        let remote_text = (remote_mem as usize + 512) as *mut u16;

        for i in 0..count {
            // Получаем позицию элемента
            SendMessageW(
                lv,
                LVM_GETITEMPOSITION,
                WPARAM(i as usize),
                LPARAM(remote_point as isize),
            );
            let mut pt = POINT::default();
            let _ = ReadProcessMemory(
                h_proc,
                remote_point as *const _,
                &mut pt as *mut _ as *mut _,
                std::mem::size_of::<POINT>(),
                None,
            );

            // Получаем текст элемента
            let lvi = LVITEMW {
                mask: LVIF_TEXT,
                iItem: i,
                iSubItem: 0,
                pszText: PWSTR(remote_text),
                cchTextMax: 260,
                ..Default::default()
            };

            let _ = WriteProcessMemory(
                h_proc,
                remote_lvitem as *mut _,
                &lvi as *const _ as *const _,
                std::mem::size_of::<LVITEMW>(),
                None,
            );

            let len = SendMessageW(
                lv,
                LVM_GETITEMTEXTW,
                WPARAM(i as usize),
                LPARAM(remote_lvitem as isize),
            )
            .0 as usize;

            if len > 0 && len < 260 {
                let mut buf = vec![0u16; len];
                let _ = ReadProcessMemory(
                    h_proc,
                    remote_text as *const _,
                    buf.as_mut_ptr() as *mut _,
                    len * 2,
                    None,
                );
                let name = String::from_utf16_lossy(&buf);
                map.insert(name, (pt.x, pt.y));
            }
        }

        let _ = VirtualFreeEx(h_proc, remote_mem, 0, MEM_RELEASE);
        let _ = windows::Win32::Foundation::CloseHandle(h_proc);
    }
    map
}

/// Устанавливает координаты (x, y) иконкам на рабочем столе по сохранённой карте
pub fn restore_desktop_icon_positions(positions: &HashMap<String, (i32, i32)>) {
    if positions.is_empty() {
        return;
    }
    unsafe {
        let lv = match find_desktop_listview() {
            Some(h) => h,
            None => return,
        };

        let count = SendMessageW(lv, LVM_GETITEMCOUNT, WPARAM(0), LPARAM(0)).0 as i32;
        if count <= 0 {
            return;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(lv, Some(&mut pid));
        if pid == 0 {
            return;
        }

        let h_proc = match OpenProcess(
            PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
            false,
            pid,
        ) {
            Ok(h) => h,
            Err(_) => return,
        };

        let remote_mem =
            VirtualAllocEx(h_proc, None, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);

        if remote_mem.is_null() {
            let _ = windows::Win32::Foundation::CloseHandle(h_proc);
            return;
        }

        let remote_lvitem = remote_mem as *mut LVITEMW;
        let remote_text = (remote_mem as usize + 512) as *mut u16;

        for i in 0..count {
            let lvi = LVITEMW {
                mask: LVIF_TEXT,
                iItem: i,
                iSubItem: 0,
                pszText: PWSTR(remote_text),
                cchTextMax: 260,
                ..Default::default()
            };

            let _ = WriteProcessMemory(
                h_proc,
                remote_lvitem as *mut _,
                &lvi as *const _ as *const _,
                std::mem::size_of::<LVITEMW>(),
                None,
            );

            let len = SendMessageW(
                lv,
                LVM_GETITEMTEXTW,
                WPARAM(i as usize),
                LPARAM(remote_lvitem as isize),
            )
            .0 as usize;

            if len > 0 && len < 260 {
                let mut buf = vec![0u16; len];
                let _ = ReadProcessMemory(
                    h_proc,
                    remote_text as *const _,
                    buf.as_mut_ptr() as *mut _,
                    len * 2,
                    None,
                );
                let name = String::from_utf16_lossy(&buf);

                if let Some(&(x, y)) = positions.get(&name) {
                    let lparam = ((y as u16 as u32) << 16) | (x as u16 as u32);
                    SendMessageW(
                        lv,
                        LVM_SETITEMPOSITION,
                        WPARAM(i as usize),
                        LPARAM(lparam as isize),
                    );
                }
            }
        }

        let _ = VirtualFreeEx(h_proc, remote_mem, 0, MEM_RELEASE);
        let _ = windows::Win32::Foundation::CloseHandle(h_proc);
    }
}

/// Переводит ярлыки стеков с рабочего стола в служебное хранилище Дока с сохранением их координат
pub fn move_stacks_to_dock(config: &mut AppConfig) -> Result<()> {
    let current_positions = read_all_desktop_icon_positions();
    let dock_dir = AppConfig::dock_storage_dir();
    fs::create_dir_all(&dock_dir)?;

    for stack in &config.stacks {
        let clean_name = sanitize_filename(&stack.name);
        if let Some(&pos) = current_positions.get(&clean_name) {
            config.desktop_positions.insert(stack.id.clone(), pos);
        }

        if let Ok(desktop_lnk) = shortcut_path_on_desktop(stack) {
            let storage_lnk = shortcut_path_in_dock_storage(stack);
            if desktop_lnk.exists() {
                let _ = fs::rename(&desktop_lnk, &storage_lnk).or_else(|_| {
                    fs::copy(&desktop_lnk, &storage_lnk)?;
                    fs::remove_file(&desktop_lnk)
                });
            } else if !storage_lnk.exists() {
                let _ = create_or_update_shortcut(stack, &storage_lnk);
            }
        }
    }
    config.dock_mode = true;
    config.save()?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}
/// Возвращает ярлыки стеков обратно на рабочий стол и восстанавливает их прежние координаты
pub fn restore_stacks_to_desktop(config: &mut AppConfig) -> Result<()> {
    let mut name_to_pos = HashMap::new();
    for stack in &config.stacks {
        let storage_lnk = shortcut_path_in_dock_storage(stack);
        if let Ok(desktop_lnk) = shortcut_path_on_desktop(stack) {
            if storage_lnk.exists() {
                let _ = fs::rename(&storage_lnk, &desktop_lnk).or_else(|_| {
                    fs::copy(&storage_lnk, &desktop_lnk)?;
                    fs::remove_file(&storage_lnk)
                });
            } else if !desktop_lnk.exists() {
                let _ = create_or_update_shortcut(stack, &desktop_lnk);
            }
        }
        if let Some(&pos) = config.desktop_positions.get(&stack.id) {
            name_to_pos.insert(sanitize_filename(&stack.name), pos);
        }
    }
    config.dock_mode = false;
    config.save()?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    // Небольшая пауза, чтобы Explorer обновил элементы SysListView32, затем возврат координат
    std::thread::sleep(std::time::Duration::from_millis(250));
    restore_desktop_icon_positions(&name_to_pos);
    Ok(())
}
/// Скрывает или показывает стандартный значок «Корзина» на рабочем столе Windows
pub fn set_desktop_recycle_bin_hidden(hide: bool) -> anyhow::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_DWORD,
    };
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    let subkey: Vec<u16> =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\HideDesktopIcons\\NewStartPanel\0"
            .encode_utf16()
            .collect();
    let val_name: Vec<u16> = "{645FF040-5081-101B-9F08-00AA002F954E}\0"
        .encode_utf16()
        .collect();
    let val: u32 = if hide { 1 } else { 0 };

    unsafe {
        let mut hkey = HKEY::default();
        if RegCreateKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey).is_ok() {
            let bytes = val.to_le_bytes();
            let _ = RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_DWORD, Some(&bytes));
        }
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}
