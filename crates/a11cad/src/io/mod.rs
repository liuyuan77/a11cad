//! 导出模块（骨架）。
//!
//! 目标：将解析后的实体导出为 SVG / PDF 等格式。

use std::path::Path;

/// 导出为 SVG（待实现）。
pub fn export_svg<P: AsRef<Path>>(_path: P) -> Result<(), String> {
    Err("io::export_svg 尚未实现".to_string())
}

/// 导出为 PDF（待实现）。
pub fn export_pdf<P: AsRef<Path>>(_path: P) -> Result<(), String> {
    Err("io::export_pdf 尚未实现".to_string())
}

// TODO: 实现 SVG / PDF 导出。
