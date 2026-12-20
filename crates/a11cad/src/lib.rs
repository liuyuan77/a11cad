//! a11cad 核心库。
//!
//! CLI（`a11cad`）与 GUI（`a11cad-gui`）两个可执行入口共用本库。
//! 实现路线：黑盒观察 + 公开 DXF/DWG 规范，独立实现，不接触任何 GPL 源码。

pub mod angle;
pub mod api;
pub mod command;
pub mod document;
pub mod dxf;
pub mod entity;
pub mod io;
pub mod objects;
pub mod shell;

/// 与 CLI 共享的版本号。
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// 统一命令帮助文本，供 CLI 与 GUI 复用，避免两处重复。
///
/// 命令清单来自 `command` 层的单一真源，不在这里另写一份。
pub fn usage(program: &str) -> String {
    format!(
        "a11cad {VERSION}\n\n\
         用法:\n\
         \x20 {program} <命令> [参数]   执行单条命令并联机运行\n\
         \x20 {program} shell           进入交互式命令行\n\
         \x20 {program} script <文件>    执行 .scr 脚本\n\n\
         {commands}",
        commands = command::help_text()
    )
}
