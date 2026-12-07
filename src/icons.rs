use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, SelectObject, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHGetImageList, SHFILEINFOW, SHGFI_SYSICONINDEX, SHIL_EXTRALARGE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO,
};

pub struct IconCache {
    textures: HashMap<String, TextureHandle>,
}

impl Default for IconCache {
    fn default() -> Self {
        Self {
            textures: HashMap::new(),
        }
    }
}

impl IconCache {
    pub fn get_or_load_file_icon(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<TextureHandle> {
        let key = format!("file:{}", path.to_string_lossy().to_lowercase());
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex.clone());
        }

        if let Some(color_img) = extract_shell_icon_48(path) {
            let tex = ctx.load_texture(&key, color_img, TextureOptions::LINEAR);
            self.textures.insert(key, tex.clone());
            return Some(tex);
        }
        None
    }

    pub fn get_or_load_custom_icon(
        &mut self,
        ctx: &egui::Context,
        icon_path: Option<&PathBuf>,
        icon_index: i32,
        fallback_exe: &Path,
    ) -> Option<TextureHandle> {
        let target = icon_path.map(|p| p.as_path()).unwrap_or(fallback_exe);
        let key = format!(
            "custom:{}:{}",
            target.to_string_lossy().to_lowercase(),
            icon_index
        );
        if let Some(tex) = self.textures.get(&key) {
            return Some(tex.clone());
        }

        let img = extract_icon_from_binary(target, icon_index, 48)
            .or_else(|| extract_shell_icon_48(target));

        if let Some(color_img) = img {
            let tex = ctx.load_texture(&key, color_img, TextureOptions::LINEAR);
            self.textures.insert(key, tex.clone());
            return Some(tex);
        }
        None
    }
}

fn to_wide(path: &Path) -> Vec<u16> {
    path.as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Извлекает системную иконку 48x48 через SHGetImageList (SHIL_EXTRALARGE)
fn extract_shell_icon_48(path: &Path) -> Option<ColorImage> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let wide = to_wide(path);
        let mut shfi = SHFILEINFOW::default();

        let res = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_SYSICONINDEX,
        );

        if res == 0 {
            return None;
        }

        let image_list: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
        let hicon = image_list.GetIcon(shfi.iIcon, ILD_TRANSPARENT.0).ok()?;
        if hicon.is_invalid() {
            return None;
        }

        let img = hicon_to_color_image(hicon);
        let _ = DestroyIcon(hicon);
        img
    }
}

/// Извлекает конкретную иконку по индексу из .ico, .exe или .dll
fn extract_icon_from_binary(path: &Path, index: i32, size: u32) -> Option<ColorImage> {
    if !path.exists() {
        return None;
    }
    unsafe {
        let wide = to_wide(path);
        let mut path_buf = [0u16; 260];
        let copy_len = wide.len().min(259);
        path_buf[..copy_len].copy_from_slice(&wide[..copy_len]);

        let mut hicons = [HICON::default(); 1];
        let mut icon_ids = [0u32; 1];

        let extracted = PrivateExtractIconsW(
            &path_buf,
            index,
            size as i32,
            size as i32,
            Some(&mut hicons),
            Some(icon_ids.as_mut_ptr()),
            0,
        );

        if extracted > 0 && !hicons[0].is_invalid() {
            let img = hicon_to_color_image(hicons[0]);
            let _ = DestroyIcon(hicons[0]);
            return img;
        }
    }
    None
}

/// Конвертирует WinAPI HICON в egui::ColorImage с сохранением альфа-канала
unsafe fn hicon_to_color_image(hicon: HICON) -> Option<ColorImage> {
    let mut icon_info = ICONINFO::default();
    if GetIconInfo(hicon, &mut icon_info).is_err() {
        return None;
    }

    let hbm_color = icon_info.hbmColor;
    let hbm_mask = icon_info.hbmMask;

    let result = if !hbm_color.is_invalid() {
        let mut bmp = BITMAP::default();
        GetObjectW(
            hbm_color,
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as *mut _),
        );

        let width = bmp.bmWidth;
        let height = bmp.bmHeight.abs();
        if width <= 0 || height <= 0 {
            None
        } else {
            let hdc = CreateCompatibleDC(None);
            let old_obj = SelectObject(hdc, hbm_color);

            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height, // top-down DIB
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };

            let pixel_count = (width * height) as usize;
            let mut bgra = vec![0u8; pixel_count * 4];

            let lines = GetDIBits(
                hdc,
                hbm_color,
                0,
                height as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            );

            SelectObject(hdc, old_obj);
            let _ = DeleteDC(hdc);

            if lines == 0 {
                None
            } else {
                let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
                let mut rgba = Vec::with_capacity(pixel_count * 4);

                for px in bgra.chunks_exact(4) {
                    let b = px[0];
                    let g = px[1];
                    let r = px[2];
                    let a = if has_alpha {
                        px[3]
                    } else if r == 0 && g == 0 && b == 0 {
                        0
                    } else {
                        255
                    };
                    rgba.extend_from_slice(&[r, g, b, a]);
                }

                Some(ColorImage::from_rgba_unmultiplied(
                    [width as usize, height as usize],
                    &rgba,
                ))
            }
        }
    } else {
        None
    };

    if !hbm_color.is_invalid() {
        let _ = DeleteObject(hbm_color);
    }
    if !hbm_mask.is_invalid() {
        let _ = DeleteObject(hbm_mask);
    }

    result
}
