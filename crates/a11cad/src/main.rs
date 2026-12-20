//! a11cad 命令行入口。
//!
//! 与 GUI / HTTP 入口共用核心库：命令语义由 `command` 层统一定义，
//! 这里只负责把进程参数拼成命令文本并转调命令层。

use std::process::ExitCode;

use a11cad::command::{execute, help_text, parse_text};
use a11cad::document::DocumentManager;
use a11cad::{shell, usage, VERSION};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let program = "a11cad";

    let Some(first) = args.first() else {
        println!("{}", usage(program));
        return ExitCode::FAILURE;
    };

    // 元命令：版本 / 帮助 / shell / 脚本。
    match first.as_str() {
        "version" | "-V" | "--version" => {
            println!("a11cad {VERSION}");
            return ExitCode::SUCCESS;
        }
        "help" | "-h" | "--help" => {
            println!("{}", usage(program));
            return ExitCode::SUCCESS;
        }
        "shell" => {
            let mut mgr = DocumentManager::new();
            return match shell::run_interactive(&mut mgr) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("a11cad shell: {e}");
                    ExitCode::FAILURE
                }
            };
        }
        "script" => {
            let Some(path) = args.get(1) else {
                eprintln!("a11cad: script 需要脚本路径，例: a11cad script draw.scr");
                return ExitCode::FAILURE;
            };
            let mut mgr = DocumentManager::new();
            return match shell::run_script(&mut mgr, path) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("a11cad: {e}");
                    ExitCode::FAILURE
                }
            };
        }
        _ => {}
    }

    // 其余一律视为统一命令：拼成文本 → 命令层解析 → 命令层执行。
    let line = args.join(" ");
    let mut mgr = DocumentManager::new();
    match parse_text(&line)
        .map_err(|e| format!("{e}\n{}", help_text()))
        .and_then(|cmd| execute(&cmd, &mut mgr))
    {
        Ok(result) => {
            println!("{}", result.text);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("a11cad: {e}");
            ExitCode::FAILURE
        }
    }
}
