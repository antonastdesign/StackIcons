use crate::config::AppLanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

pub fn resolve_lang(setting: AppLanguage) -> Lang {
    match setting {
        AppLanguage::Russian => Lang::Ru,
        AppLanguage::English => Lang::En,
        AppLanguage::System => detect_system_lang(),
    }
}

fn detect_system_lang() -> Lang {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegOpenKeyW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, REG_VALUE_TYPE,
    };

    let subkey: Vec<u16> = "Control Panel\\International\0".encode_utf16().collect();
    let val_name: Vec<u16> = "LocaleName\0".encode_utf16().collect();

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), &mut hkey).is_ok() {
            let mut buf = [0u16; 32];
            let mut byte_len = (buf.len() * 2) as u32;
            let mut reg_type = REG_VALUE_TYPE::default();
            if RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                Some(&mut reg_type),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut byte_len),
            )
            .is_ok()
            {
                let len = (byte_len as usize / 2).saturating_sub(1);
                let locale = String::from_utf16_lossy(&buf[..len]).to_lowercase();
                if locale.starts_with("ru") {
                    return Lang::Ru;
                }
            }
        }
    }
    Lang::En
}

pub struct Strings {
    // Навигация и общие элементы
    pub my_stacks: &'static str,
    pub create_new_stack: &'static str,
    pub no_stacks_yet: &'static str,
    pub delete_stack: &'static str,
    pub settings: &'static str,
    pub browse: &'static str,
    pub reset: &'static str,
    pub on_label: &'static str,
    pub off_label: &'static str,
    pub window_title: &'static str,

    // Стартовый экран-инструкция
    pub welcome_title: &'static str,
    pub welcome_subtitle: &'static str,
    pub welcome_steps: [&'static str; 8],
    pub create_first_stack_btn: &'static str,
    pub select_folder_dialog: &'static str,
    pub new_stack_default_name: &'static str,
    pub stack_created_status: &'static str,

    // Страница «Настройки»
    pub settings_title: &'static str,
    pub appearance_section: &'static str,
    pub language_title: &'static str,
    pub language_subtitle: &'static str,
    pub lang_system: &'static str,
    pub lang_russian: &'static str,
    pub lang_english: &'static str,

    pub theme_title: &'static str,
    pub theme_subtitle: &'static str,
    pub theme_system: &'static str,
    pub theme_light: &'static str,
    pub theme_dark: &'static str,

    pub dock_title: &'static str,
    pub dock_subtitle: &'static str,
    pub dock_position_label: &'static str,
    pub pos_bottom: &'static str,
    pub pos_top: &'static str,
    pub pos_left: &'static str,
    pub pos_right: &'static str,
    pub dock_margin_label: &'static str,
    pub dock_autostart: &'static str,
    pub dock_recycle_bin: &'static str,
    pub stacks_moved_to_dock: &'static str,
    pub stacks_restored_to_desktop: &'static str,

    // О программе
    pub about_section: &'static str,
    pub about_copyright: &'static str,
    pub about_desc: &'static str,
    pub about_authors: &'static str,
    pub about_author_name: &'static str,
    pub about_vk_name: &'static str,
    pub about_author_role: &'static str,
    pub about_ai_role: &'static str,
    pub about_inspired: &'static str,
    pub about_license: &'static str,
    pub about_source_prefix: &'static str,
    pub about_more_prefix: &'static str,
    pub about_and: &'static str,

    // Редактор стека
    pub stack_editor_title: &'static str,
    pub stack_name_label: &'static str,
    pub stack_folder_label: &'static str,
    pub stack_mode_title: &'static str,
    pub stack_mode_subtitle: &'static str,
    pub mode_auto: &'static str,
    pub mode_fan: &'static str,
    pub mode_grid: &'static str,
    pub grid_columns_label: &'static str,
    pub auto_threshold_label: &'static str,
    pub stack_icon_label: &'static str,
    pub default_app_icon: &'static str,
    pub choose_icon_btn: &'static str,
    pub choose_icon_filter: &'static str,
    pub test_expand_btn: &'static str,
    pub update_dock_stack_btn: &'static str,
    pub update_desktop_shortcut_btn: &'static str,
    pub shortcut_updated_status: &'static str,
    pub show_grid_title_title: &'static str,
    pub show_grid_title_subtitle: &'static str,

    // Док и всплывающие стеки
    pub configure_stacks: &'static str,
    pub restore_desktop_icons: &'static str,
    pub open_recycle_bin: &'static str,
    pub empty_recycle_bin: &'static str,
    pub recycle_bin_full: &'static str,
    pub recycle_bin_empty: &'static str,
    pub search_prefix: &'static str,
    pub folder_empty: &'static str,
    pub dock_show_labels: &'static str,
    pub recycle_bin_short: &'static str,

    // Проверка обновлений
    pub update_up_to_date: &'static str,
    pub update_not_checked: &'static str,
    pub update_checking: &'static str,
    pub update_available_prefix: &'static str,
    pub update_error: &'static str,
    pub update_last_check_prefix: &'static str,
    pub update_today_at: &'static str,
    pub update_yesterday_at: &'static str,
    pub update_never: &'static str,
    pub update_check_btn: &'static str,
    pub update_download_btn: &'static str,
    pub update_download_url: &'static str,
}

pub fn tr(lang: Lang) -> &'static Strings {
    match lang {
        Lang::Ru => &STRINGS_RU,
        Lang::En => &STRINGS_EN,
    }
}

static STRINGS_RU: Strings = Strings {
    my_stacks: "Мои стеки",
    create_new_stack: "Создать новый стек",
    no_stacks_yet: "Пока нет ни одного стека",
    delete_stack: "Удалить стек",
    settings: "Настройки",
    browse: "Обзор…",
    reset: "Сбросить",
    on_label: "Вкл.",
    off_label: "Выкл.",
    window_title: "Stack Icons — Менеджер стеков",

    welcome_title: "Добро пожаловать в Stack Icons",
    welcome_subtitle: "Чтобы создать свой первый стек на рабочем столе или в Доке:",
    welcome_steps: [
        "Соберите ярлыки нужных программ, файлов или папок и рассортируйте их по категориям в отдельные папки.",
        "Переместите эти папки в системную директорию программы: Документы\\Stack Icons\\Icons.",
        "Нажмите «Создать новый стек» в левой панели (или кнопку ниже).",
        "Выберите одну из созданных папок с ярлыками.",
        "При необходимости измените название стека и назначьте ему иконку (её можно выбрать прямо из той же папки Icons).",
        "Выберите режим раскрытия: Авто, Веер или Сетка.",
        "Укажите количество колонок в сетке и порог автоматического перехода в сетку.",
        "Нажмите «Создать / обновить ярлык на рабочем столе» — либо соберите все стеки в панель Дока в разделе «Настройки».",
    ],
    create_first_stack_btn: "Создать первый стек",
    select_folder_dialog: "Выберите папку для нового стека",
    new_stack_default_name: "Новый стек",
    stack_created_status: "Новый стек создан. Нажмите «Создать / обновить ярлык на рабочем столе»",

    settings_title: "Настройки",
    appearance_section: "Внешний вид и поведение",
    language_title: "Язык интерфейса",
    language_subtitle: "Выберите язык приложения или используйте язык Windows",
    lang_system: "Как в системе",
    lang_russian: "Русский",
    lang_english: "English",

    theme_title: "Тема приложения",
    theme_subtitle: "Выберите светлую, тёмную или системную тему оформления",
    theme_system: "Как в системе",
    theme_light: "Светлая",
    theme_dark: "Тёмная",

    dock_title: "Собрать все стеки в Док",
    dock_subtitle: "Скрыть ярлыки с рабочего стола и объединить стеки в панель Дока",
    dock_position_label: "Расположение:",
    pos_bottom: "Снизу",
    pos_top: "Сверху",
    pos_left: "Слева",
    pos_right: "Справа",
    dock_margin_label: "Отступ от края:",
    dock_autostart: "Запускать Док автоматически при входе в Windows",
    dock_recycle_bin: "Переместить Корзину в Док",
    stacks_moved_to_dock: "Стеки собраны в Док, координаты на столе сохранены",
    stacks_restored_to_desktop: "Ярлыки стеков возвращены на рабочий стол",


    about_section: "О программе",
    about_copyright: "© 2026 Антон Астафуров. Все права защищены.",
    about_desc: "Современный менеджер иконок рабочего стола и док-панель на Windows.",
    about_authors: "Авторы проекта:",
    about_author_name: "Антон Астафуров",
    about_vk_name: "ВКонтакте",

    about_author_role: "— доработка, дизайн и тестирование",
    about_ai_role: "ИИ-ассистент Google — архитектура и разработка на Rust",
    about_inspired: "Вдохновлено оригинальной программой Standalone Stack 2",
    about_license: "Лицензия: Freeware (бесплатно для личного использования).",
    about_source_prefix: "Исходный код программы доступен на",
    about_more_prefix: "Больше информации",
    about_and: "и",

    stack_editor_title: "Настройка стека",
    stack_name_label: "Название стека",
    stack_folder_label: "Целевая папка с ярлыками программ",
    stack_mode_title: "Режим раскрытия",
    stack_mode_subtitle: "Выберите отображение элементов: веер, сетка или авто",
    mode_auto: "Авто",
    mode_fan: "Веер",
    mode_grid: "Сетка",
    grid_columns_label: "Колонок в сетке:",
    auto_threshold_label: "Порог перехода в сетку:",
    stack_icon_label: "Иконка ярлыка стека",
    default_app_icon: "Стандартная иконка приложения",
    choose_icon_btn: "Выбрать иконку…",
    choose_icon_filter: "Иконки и программы",
    test_expand_btn: "Тест раскрытия",
    update_dock_stack_btn: "Обновить стек в Доке",
    update_desktop_shortcut_btn: "Создать / обновить ярлык на рабочем столе",
    shortcut_updated_status: "Ярлык успешно обновлён",
    show_grid_title_title: "Показывать название стека в сетке",
    show_grid_title_subtitle: "Отображать имя стека сверху при раскрытии сеткой",


    configure_stacks: "Настроить стеки",
    restore_desktop_icons: "Вернуть ярлыки на рабочий стол",
    open_recycle_bin: "Открыть Корзину",
    empty_recycle_bin: "Очистить Корзину",
    recycle_bin_full: "Корзина (есть файлы)",
    recycle_bin_empty: "Корзина (пуста)",
    dock_show_labels: "Показывать названия под иконками (в горизонтальном Доке)",
    recycle_bin_short: "Корзина",

    search_prefix: "Поиск:",
    folder_empty: "Папка пуста",

    update_up_to_date: "Установлена последняя версия",
    update_not_checked: "Проверка обновлений не выполнялась",
    update_checking: "Проверка наличия обновлений…",
    update_available_prefix: "Доступно обновление:",
    update_error: "Не удалось проверить обновления",
    update_last_check_prefix: "Последняя проверка:",
    update_today_at: "Сегодня в",
    update_yesterday_at: "Вчера в",
    update_never: "никогда",
    update_check_btn: "Проверить наличие обновлений",
    update_download_btn: "Скачать с GitVerse",
    update_download_url: "https://gitverse.ru/antonastdesign/StackIcons/releases",

};

static STRINGS_EN: Strings = Strings {
    my_stacks: "My Stacks",
    create_new_stack: "Create new stack",
    no_stacks_yet: "No stacks created yet",
    delete_stack: "Delete stack",
    settings: "Settings",
    browse: "Browse…",
    reset: "Reset",
    on_label: "On",
    off_label: "Off",
    window_title: "Stack Icons — Stack Manager",

    welcome_title: "Welcome to Stack Icons",
    welcome_subtitle: "To create your first stack on the desktop or in the Dock:",
    welcome_steps: [
        "Gather shortcuts to your favorite apps, files, or folders and organize them into separate category folders.",
        "Move these folders into the app's system directory: Documents\\Stack Icons\\Icons.",
        "Click \"Create new stack\" in the left sidebar (or use the button below).",
        "Select one of the folders you created.",
        "Optionally rename the stack and assign a custom icon (you can pick one right from the same Icons folder).",
        "Choose the display mode: Auto, Fan, or Grid.",
        "Set the number of grid columns and the auto-grid threshold.",
        "Click \"Create / update desktop shortcut\" — or combine all stacks into a Dock bar in Settings.",
    ],
    create_first_stack_btn: "Create first stack",
    select_folder_dialog: "Select folder for the new stack",
    new_stack_default_name: "New Stack",
    stack_created_status: "New stack created. Click \"Create / update desktop shortcut\"",

    settings_title: "Settings",
    appearance_section: "Appearance & Behavior",
    language_title: "App language",
    language_subtitle: "Choose display language or follow Windows system language",
    lang_system: "System default",
    lang_russian: "Русский",
    lang_english: "English",

    theme_title: "App theme",
    theme_subtitle: "Select light, dark, or system default theme",
    theme_system: "Use system setting",
    theme_light: "Light",
    theme_dark: "Dark",
    dock_title: "Combine all stacks into Dock",
    dock_subtitle: "Hide desktop shortcuts and group stacks into a floating Dock bar",
    dock_position_label: "Position:",
    pos_bottom: "Bottom",
    pos_top: "Top",
    pos_left: "Left",
    pos_right: "Right",
    dock_margin_label: "Edge margin:",
    dock_autostart: "Start Dock automatically with Windows",
    dock_recycle_bin: "Move Recycle Bin to Dock",
    stacks_moved_to_dock: "Stacks moved to Dock, desktop positions saved",
    stacks_restored_to_desktop: "Stack shortcuts restored to desktop",
    about_section: "About",
    about_copyright: "© 2026 Anton Astafurov. All rights reserved.",
    about_desc: "Modern desktop stack manager and Dock bar for Windows.",
    about_authors: "Authors:",
    about_author_name: "Anton Astafurov",
    about_vk_name: "VK",
    about_author_role: "— design, development & testing",
    about_ai_role: "Google AI Assistant — Rust architecture & engineering",
    about_inspired: "Inspired by the original Standalone Stack 2",
    about_license: "License: Freeware (free for personal use).",
    about_source_prefix: "Source code is available on",
    about_more_prefix: "More info on",
    about_and: "and",
    stack_editor_title: "Stack settings",
    stack_name_label: "Stack name",
    stack_folder_label: "Target folder with shortcuts or files",
    stack_mode_title: "Display mode",
    stack_mode_subtitle: "Choose how stack items expand: fan, grid, or auto",
    mode_auto: "Auto",
    mode_fan: "Fan",
    mode_grid: "Grid",
    grid_columns_label: "Grid columns:",
    auto_threshold_label: "Auto-grid threshold:",
    stack_icon_label: "Stack shortcut icon",
    default_app_icon: "Default application icon",
    choose_icon_btn: "Choose icon…",
    choose_icon_filter: "Icons and programs",
    test_expand_btn: "Test expand",
    update_dock_stack_btn: "Update stack in Dock",
    update_desktop_shortcut_btn: "Create / update desktop shortcut",
    shortcut_updated_status: "Shortcut updated successfully",
    show_grid_title_title: "Show stack title in Grid mode",
    show_grid_title_subtitle: "Display the stack name at the top in Grid mode",
    configure_stacks: "Configure stacks",
    restore_desktop_icons: "Restore shortcuts to desktop",
    open_recycle_bin: "Open Recycle Bin",
    empty_recycle_bin: "Empty Recycle Bin",
    recycle_bin_full: "Recycle Bin (full)",
    recycle_bin_empty: "Recycle Bin (empty)",
    dock_show_labels: "Show labels under icons (horizontal Dock only)",
    recycle_bin_short: "Recycle Bin",
    search_prefix: "Search:",
    folder_empty: "Folder is empty",

    update_up_to_date: "You're up to date",
    update_not_checked: "Updates have not been checked yet",
    update_checking: "Checking for updates…",
    update_available_prefix: "Update available:",
    update_error: "Failed to check for updates",
    update_last_check_prefix: "Last checked:",
    update_today_at: "Today at",
    update_yesterday_at: "Yesterday at",
    update_never: "never",
    update_check_btn: "Check for updates",
    update_download_btn: "Download from GitHub",
    update_download_url: "https://github.com",
};
