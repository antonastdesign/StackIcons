use crate::i18n::{Lang, Strings};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub enum UpdateCheckOutcome {
    UpToDate,
    UpdateAvailable(String), // Например, "v1.3.0"
    Error,
}

/// Выполняет синхронный HTTPS-запрос через системный WinHTTP (вызывать из фонового потока!)
pub fn check_for_updates(lang: Lang) -> UpdateCheckOutcome {
    let current = parse_semver(env!("CARGO_PKG_VERSION")).unwrap_or((1, 2, 0));

    let latest_tag = match lang {
        Lang::Ru => fetch_latest_tag_gitverse(),
        _ => fetch_latest_tag_github(),
    };

    match latest_tag {
        Some(tag) => {
            if let Some(remote) = parse_semver(&tag) {
                if remote > current {
                    let display_tag = if tag.starts_with('v') {
                        tag
                    } else {
                        format!("v{}", tag)
                    };
                    UpdateCheckOutcome::UpdateAvailable(display_tag)
                } else {
                    UpdateCheckOutcome::UpToDate
                }
            } else {
                UpdateCheckOutcome::Error
            }
        }
        None => UpdateCheckOutcome::Error,
    }
}

fn fetch_latest_tag_github() -> Option<String> {
    if let Some(body) = winhttp_get(
        "https://github.com",
        "/repos/antonastdesign/StackIcons/releases/latest",
    ) {
        if let Some(tag) = extract_json_string(&body, "tag_name") {
            return Some(tag);
        }
    }

    // Запасной вариант через страницу релизов (работает даже при лимите GitHub API)
    let html = winhttp_get("github.com", "/antonastdesign/StackIcons/releases")?;
    find_repo_release_tag(&html, "/antonastdesign/StackIcons/releases/tag/")
}

fn fetch_latest_tag_gitverse() -> Option<String> {
    if let Some(body) = winhttp_get(
        "api.gitverse.ru",
        "/repos/antonastdesign/StackIcons/releases",
    ) {
        if let Some(tag) = extract_json_string(&body, "tag_name") {
            return Some(tag);
        }
    }

    let html = winhttp_get("gitverse.ru", "/antonastdesign/StackIcons/releases")?;
    find_repo_release_tag(&html, "/antonastdesign/StackIcons/releases/tag/")
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let idx = json.find(&needle)?;
    let rest = &json[idx + needle.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let val_start = &after_colon[1..];
    let end_quote = val_start.find('"')?;
    Some(val_start[..end_quote].to_string())
}

fn find_repo_release_tag(html: &str, prefix: &str) -> Option<String> {
    let mut best: Option<((u32, u32, u32), String)> = None;
    let lower_html = html.to_ascii_lowercase();
    let lower_prefix = prefix.to_ascii_lowercase();
    let mut search_from = 0;

    while let Some(pos) = lower_html[search_from..].find(&lower_prefix) {
        let tag_start = search_from + pos + prefix.len();
        let slice = &html[tag_start..];
        let end = slice
            .find(|c: char| matches!(c, '"' | '\'' | '/' | '?' | '#' | '<' | '>' | ' '))
            .unwrap_or(slice.len());
        let raw_tag = &slice[..end];
        if let Some(ver) = parse_semver(raw_tag) {
            if best.as_ref().map_or(true, |(b_ver, _)| ver > *b_ver) {
                let clean = raw_tag.trim_start_matches(['v', 'V']);
                best = Some((ver, format!("v{}", clean)));
            }
        }
        search_from = tag_start;
    }
    best.map(|(_, tag)| tag)
}

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next()?.parse::<u32>().ok()?;
    let patch = parts.next()?.parse::<u32>().ok()?;
    Some((major, minor, patch))
}

fn winhttp_get(host: &str, path: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Networking::WinHttp::{
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
        WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    };

    let ua: Vec<u16> = "StackIcons-Updater/1.0\0".encode_utf16().collect();
    let host_w: Vec<u16> = host.encode_utf16().chain(std::iter::once(0)).collect();
    let verb_w: Vec<u16> = "GET\0".encode_utf16().collect();
    let path_w: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let h_session = WinHttpOpen(
            PCWSTR(ua.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if h_session.is_null() {
            return None;
        }

        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), 443, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let h_request = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return None;
        }

        let headers: Vec<u16> = "Accept: application/vnd.github+json, text/html\r\n\0"
            .encode_utf16()
            .collect();
        let sent = WinHttpSendRequest(
            h_request,
            Some(&headers[..headers.len() - 1]),
            None,
            0,
            0,
            0,
        )
        .is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();

        let mut data = Vec::new();
        if sent {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read = 0u32;
                if WinHttpReadData(h_request, chunk.as_mut_ptr() as *mut _, avail, &mut read)
                    .is_err()
                    || read == 0
                {
                    break;
                }
                data.extend_from_slice(&chunk[..read as usize]);
                if data.len() > 512 * 1024 {
                    break;
                }
            }
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);

        if data.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&data).into_owned())
        }
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Форматирует Unix-время последней проверки в локальном времени Windows:
/// «Последняя проверка: Сегодня в 14:06» или «Последняя проверка: 20.12.2026 в 14:06»
pub fn format_last_check(ts_secs: Option<u64>, t: &Strings) -> String {
    let Some(ts) = ts_secs else {
        return format!("{} {}", t.update_last_check_prefix, t.update_never);
    };

    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime};

    unsafe {
        // Переводим Unix timestamp (1970) в Windows FILETIME (1601)
        let ticks = (ts + 11_644_473_600) * 10_000_000;
        let ft_utc = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };

        let mut st_utc = SYSTEMTIME::default();
        if FileTimeToSystemTime(&ft_utc, &mut st_utc).is_err() {
            return format!("{} {}", t.update_last_check_prefix, t.update_never);
        }

        // Получаем смещение локального часового пояса
        let now_local = GetLocalTime();
        let mut ft_now_local = FILETIME::default();
        let _ = SystemTimeToFileTime(&now_local, &mut ft_now_local);

        let now_unix = now_unix_secs();
        let now_utc_ticks = (now_unix + 11_644_473_600) * 10_000_000;
        let now_local_ticks =
            ((ft_now_local.dwHighDateTime as u64) << 32) | (ft_now_local.dwLowDateTime as u64);
        let tz_offset_ticks = now_local_ticks as i64 - now_utc_ticks as i64;

        let local_ticks = (ticks as i64 + tz_offset_ticks).max(0) as u64;
        let ft_local = FILETIME {
            dwLowDateTime: local_ticks as u32,
            dwHighDateTime: (local_ticks >> 32) as u32,
        };
        let mut st = SYSTEMTIME::default();
        if FileTimeToSystemTime(&ft_local, &mut st).is_err() {
            return format!("{} {}", t.update_last_check_prefix, t.update_never);
        }

        let time_str = format!("{:02}:{:02}", st.wHour, st.wMinute);
        let today_days = now_local_ticks / 864_000_000_000;
        let check_days = local_ticks / 864_000_000_000;

        if today_days == check_days {
            format!(
                "{} {} {}",
                t.update_last_check_prefix, t.update_today_at, time_str
            )
        } else if today_days == check_days + 1 {
            format!(
                "{} {} {}",
                t.update_last_check_prefix, t.update_yesterday_at, time_str
            )
        } else {
            format!(
                "{} {:02}.{:02}.{:04} {}",
                t.update_last_check_prefix, st.wDay, st.wMonth, st.wYear, time_str
            )
        }
    }
}
