use std::cmp::Ordering;
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;

#[derive(Debug, Clone)]
pub struct StackItem {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

pub fn scan_directory(dir: &Path) -> Vec<StackItem> {
    let mut items = Vec::new();

    let entries = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return items,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n,
            None => continue,
        };

        // Пропускаем системные служебные файлы Windows
        let lower = file_name.to_ascii_lowercase();
        if lower == "desktop.ini" || lower == "thumbs.db" || lower.starts_with("~$") {
            continue;
        }

        // Проверяем атрибуты скрытости и системности в Windows
        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        let attrs = metadata.file_attributes();
        if (attrs & FILE_ATTRIBUTE_HIDDEN) != 0 || (attrs & FILE_ATTRIBUTE_SYSTEM) != 0 {
            continue;
        }

        let is_dir = metadata.is_dir();

        // Убираем расширение .lnk для чистого отображения как в Standalone Stack 2
        let display_name = if !is_dir && lower.ends_with(".lnk") {
            path.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(file_name)
                .to_string()
        } else {
            file_name.to_string()
        };

        items.push(StackItem {
            name: display_name,
            path,
            is_dir,
        });
    }

    // Сортировка: сначала папки по алфавиту, затем файлы по алфавиту (без учёта регистра)
    items.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    items
}
