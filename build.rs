use std::fs;
use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");

    let ico_path = Path::new("assets/app.ico");
    if !ico_path.exists() {
        let _ = fs::create_dir_all("assets");
        generate_default_winui_ico(ico_path);
    }

    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/app.ico");
    res.set("ProductName", "Stack Icons");
    res.set("FileDescription", "Stack Icons — Менеджер иконок рабочего стола для Windows");
    let _ = res.compile();
}

fn generate_default_winui_ico(path: &Path) {
    let size = 64u32;
    let mut img = image::RgbaImage::new(size, size);

    for y in 0..size {
        for x in 0..size {
            // Задняя карточка стека
            let in_back = x >= 16 && x <= 54 && y >= 8 && y <= 46;
            // Средняя карточка стека
            let in_mid = x >= 12 && x <= 50 && y >= 14 && y <= 52;
            // Передняя карточка стека (основная синяя WinUI)
            let in_front = x >= 8 && x <= 46 && y >= 20 && y <= 58;

            let px = if in_front {
                image::Rgba([0, 120, 212, 255]) // #0078D4
            } else if in_mid {
                image::Rgba([43, 152, 232, 255])
            } else if in_back {
                image::Rgba([96, 205, 255, 255]) // #60CDFF
            } else {
                image::Rgba([0, 0, 0, 0])
            };
            img.put_pixel(x, y, px);
        }
    }

    let _ = img.save(path);
}
