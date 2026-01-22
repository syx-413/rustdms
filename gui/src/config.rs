use crate::types::YRangeMode;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Serialize, Deserialize)]
pub struct AppConfig {
    pub last_file_path: Option<String>,
    pub points_per_cycle: usize,
    pub default_y_range: YRangeMode,
    pub max_plot_points: usize,
    pub external_cli_path: Option<String>,
    pub keep_lod: bool,
    pub fullscreen: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            last_file_path: None,
            points_per_cycle: 128,
            default_y_range: YRangeMode::Auto,
            max_plot_points: 8000,
            external_cli_path: None,
            keep_lod: true,
            fullscreen: false,
        }
    }
}
impl AppConfig {
    pub fn load() -> (Self, Option<String>) {
        let config_path = "config.json";
        match fs::read_to_string(config_path) {
            Ok(content) => {
                match serde_json::from_str::<AppConfig>(&content) {
                    Ok(config) => {
                        // (no migration needed) 若旧配置包含 legacy 字段，serde 会忽略未知字段。
                        (config, None)
                    }
                    Err(e) => (Self::default(), Some(format!("解析配置文件失败: {}", e))),
                }
            }
            Err(e) => {
                // 这里遇到的 "os error 2" (找不到文件)
                (
                    Self::default(),
                    Some(format!("读取配置文件失败: {} \n第一次打开为正常现象", e)),
                )
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let config_path = "config.json";
        match serde_json::to_string_pretty(self) {
            Ok(content) => match fs::write(config_path, content) {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("保存配置文件失败: {}", e)),
            },
            Err(e) => Err(format!("序列化配置失败: {}", e)),
        }
    }
}
