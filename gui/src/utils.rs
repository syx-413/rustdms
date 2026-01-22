use eframe::egui::{self, FontData, FontDefinitions, FontFamily, IconData};
use std::fs;
use std::path::Path;

pub fn setup_chinese_font(ctx: &egui::Context) {
    let font_paths = [
        "C:/Windows/Fonts/msyhbd.ttc", // Win10/11 微软雅黑
        "C:/Windows/Fonts/msyhl.ttc",  // 微软雅黑亮体
    ];
    let mut font_bytes = None;
    for path in font_paths {
        if Path::new(path).exists()
            && let Ok(b) = fs::read(path)
        {
            font_bytes = Some(b);
            break;
        }
    }
    if let Some(bytes) = font_bytes {
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("chinese".to_owned(), FontData::from_owned(bytes).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "chinese".to_owned());
        fonts
            .families
            .get_mut(&FontFamily::Monospace)
            .unwrap()
            .push("chinese".to_owned());
        ctx.set_fonts(fonts);
    } else {
        eprintln!("Warning: 加载字体错误 C:/Windows/Fonts/.");
    }
}
pub fn load_app_icon() -> IconData {
    // include_bytes! 会把文件打包进 exe
    let icon_bytes = include_bytes!("../icon.png");

    // 直接使用 eframe 内置的函数解析 PNG
    eframe::icon_data::from_png_bytes(icon_bytes)
        .expect("无法解析 icon.png 请确保它是一个有效的 PNG 文件")
}
