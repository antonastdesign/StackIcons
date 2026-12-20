use crate::config::{DisplayMode, StackProfile};
use egui::{Pos2, Rect, Vec2};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailDirection {
    Bottom, // Хвостик снизу (панель открыта над ярлыком / доком)
    Top,    // Хвостик сверху (панель открыта под верхним краем / верхним доком)
}

#[derive(Debug, Clone)]
pub struct GridLayout {
    pub window_pos: Pos2,
    pub window_size: Vec2,
    pub panel_rect: Rect,
    pub tail_tip_x: f32,
    pub tail_dir: TailDirection,
    pub columns: usize,
    pub cell_size: Vec2,
    pub padding: f32,
}

#[derive(Debug, Clone)]
pub struct FanLayout {
    pub window_pos: Pos2,
    pub window_size: Vec2,
    pub origin_local: Pos2,
    pub bend_left: bool,
    pub item_targets: Vec<Pos2>,
}

/// Возвращает координаты курсора в логических пикселях egui и рабочую область текущего монитора
pub fn get_cursor_and_work_area(pixels_per_point: f32) -> (Pos2, Rect) {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);

        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };

        let work_rect = if GetMonitorInfoW(hmon, &mut mi).as_bool() {
            let rc = mi.rcWork;
            Rect::from_min_max(
                Pos2::new(
                    rc.left as f32 / pixels_per_point,
                    rc.top as f32 / pixels_per_point,
                ),
                Pos2::new(
                    rc.right as f32 / pixels_per_point,
                    rc.bottom as f32 / pixels_per_point,
                ),
            )
        } else {
            Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1040.0))
        };

        let cursor_logical = Pos2::new(
            pt.x as f32 / pixels_per_point,
            pt.y as f32 / pixels_per_point,
        );

        (cursor_logical, work_rect)
    }
}

pub fn resolve_effective_mode(profile: &StackProfile, item_count: usize) -> DisplayMode {
    match profile.mode {
        DisplayMode::Auto => {
            if item_count <= profile.auto_grid_threshold {
                DisplayMode::Fan
            } else {
                DisplayMode::Grid
            }
        }
        other => other,
    }
}

/// Рассчитывает геометрию всплывающей сетки с треугольным указателем («хвостиком»)
pub fn calculate_grid_layout(
    cursor: Pos2,
    work_area: Rect,
    item_count: usize,
    desired_cols: usize,
    show_title: bool,
) -> GridLayout {
    let cols = desired_cols.max(1).min(item_count.max(1));
    let rows = ((item_count.max(1) + cols - 1) / cols).max(1);

    let cell_size = Vec2::new(92.0, 94.0);
    let spacing = Vec2::new(8.0, 8.0);
    let padding = 14.0;
    let tail_height = 11.0;
    let margin = 12.0;

    let content_w = cols as f32 * cell_size.x + (cols.saturating_sub(1)) as f32 * spacing.x;
    let min_w = if show_title { 210.0 } else { 0.0 };
    let panel_w = (content_w + padding * 2.0).max(min_w);

    let header_h = if show_title { 38.0 } else { 0.0 };
    let max_panel_h = (work_area.height() * 0.72).max(180.0);
    let full_content_h =
        header_h + rows as f32 * cell_size.y + (rows.saturating_sub(1)) as f32 * spacing.y;
    let panel_h = (full_content_h + padding * 2.0).min(max_panel_h);

    let total_w = panel_w + 8.0; // небольшой запас под тень
    let total_h = panel_h + tail_height + 8.0;

    // Центрируем окно по горизонтали над курсором, но не выходим за края монитора
    let ideal_left = cursor.x - total_w * 0.5;
    let clamped_left = ideal_left.clamp(
        work_area.min.x + margin,
        (work_area.max.x - total_w - margin).max(work_area.min.x + margin),
    );

    // Определяем, открывать ли сетку вверх (хвостик снизу) или вниз (хвостик сверху)
    let space_above = cursor.y - work_area.min.y;
    let anchor_gap = 26.0; // Отступ всплывающей сетки от курсора / Дока
    let (window_top, tail_dir, panel_top_local) = if space_above >= total_h + anchor_gap + 10.0 {
        (cursor.y - total_h - anchor_gap, TailDirection::Bottom, 4.0)
    } else {
        (cursor.y + anchor_gap, TailDirection::Top, 4.0 + tail_height)
    };

    let panel_rect =
        Rect::from_min_size(Pos2::new(4.0, panel_top_local), Vec2::new(panel_w, panel_h));

    // Локальная X-координата кончика хвостика всегда указывает точно на курсор
    let tail_tip_x =
        (cursor.x - clamped_left).clamp(panel_rect.min.x + 22.0, panel_rect.max.x - 22.0);

    GridLayout {
        window_pos: Pos2::new(clamped_left, window_top),
        window_size: Vec2::new(total_w, total_h),
        panel_rect,
        tail_tip_x,
        tail_dir,
        columns: cols,
        cell_size,
        padding,
    }
}

/// Рассчитывает дугу для режима «Веер» (Fan)
pub fn calculate_fan_layout(cursor: Pos2, work_area: Rect, item_count: usize) -> FanLayout {
    let count = item_count.max(1);
    let step_y = 64.0;
    let label_space = 220.0;
    let arc_width = 76.0;

    let window_w = label_space + arc_width + 90.0;
    let window_h = (count as f32 * step_y + 90.0).min(work_area.height() * 0.85);

    // Если клик в правой половине экрана — изгибаем веер влево и рисуем подписи слева
    let bend_left = cursor.x > work_area.center().x;

    let (window_left, origin_x) = if bend_left {
        let right = (cursor.x + 42.0).min(work_area.max.x - 8.0);
        let left = (right - window_w).max(work_area.min.x + 8.0);
        (left, (cursor.x - left).clamp(40.0, window_w - 36.0))
    } else {
        let left = (cursor.x - 42.0).max(work_area.min.x + 8.0);
        (left, (cursor.x - left).clamp(36.0, window_w - 40.0))
    };

    let window_top = (cursor.y - window_h + 16.0).max(work_area.min.y + 8.0);
    let origin_local = Pos2::new(origin_x, window_h - 36.0);

    let mut item_targets = Vec::with_capacity(item_count);
    for i in 0..item_count {
        let t = (i + 1) as f32 / (count as f32);
        // Плавный параболический изгиб дуги
        let curve = (t * std::f32::consts::PI * 0.65).sin() * arc_width;
        let dx = if bend_left { -curve } else { curve };
        let dy = -((i + 1) as f32) * ((window_h - 64.0) / count as f32).min(step_y);
        item_targets.push(Pos2::new(origin_local.x + dx, origin_local.y + dy));
    }

    FanLayout {
        window_pos: Pos2::new(window_left, window_top),
        window_size: Vec2::new(window_w, window_h),
        origin_local,
        bend_left,
        item_targets,
    }
}
