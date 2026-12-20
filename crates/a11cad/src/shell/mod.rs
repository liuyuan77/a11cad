//! 交互式命令行适配器与 `.scr` 脚本执行器。
//!
//! 只负责输入采集与状态机：把一行行输入喂给命令层，命令语义、参数校验、
//! 回显全部复用 [`crate::command`] 的 [`parse_text`] / [`execute`]，
//! 不在这里重复实现任何命令。
//!
//! 两种用法：
//! - [`run_interactive`]：stdin 逐行交互，支持「输入 LINE → 逐点提示 → 回车结束」；
//! - [`run_script`]：执行 `.scr` 脚本，每行一条命令，跳过空行与 `;` 注释。
//!
//! `.scr` 是 AutoCAD 脚本的事实行格式（每行一条命令）；这里按公开行为约定
//! 独立实现解析，不接触任何受版权保护的实现表达。

use std::io::{self, BufRead, Write};

use crate::command::{execute, help_text, numeric_prompts, parse_text, resolve_alias};
use crate::document::DocumentManager;

/// 交互式 shell 的状态：可能正在等待一个数值命令的后续参数。
#[derive(Default)]
struct ShellState {
    /// 正在收集的数值命令（规范名，大写）。
    pending: Option<String>,
    /// 已收集到的数值。
    values: Vec<f64>,
}

/// 一行输入的处理结果。
#[derive(Debug)]
enum FeedOutcome {
    /// 有提示需要显示（如逐点收集）。
    Prompt(String),
    /// 无需输出。
    Silent,
    /// 请求退出（QUIT / EXIT）。
    Quit,
}

/// 交互式运行：从 stdin 读命令，输出到 stdout。
pub fn run_interactive(mgr: &mut DocumentManager) -> Result<(), String> {
    let mut state = ShellState::default();
    println!("a11cad 命令行 · 输入 HELP 查看命令，QUIT 退出");
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        match feed_line(mgr, &mut state, &line) {
            Ok(FeedOutcome::Prompt(prompt)) => {
                writeln!(out, "{prompt}").map_err(|e| e.to_string())?;
                out.flush().map_err(|e| e.to_string())?;
            }
            Ok(FeedOutcome::Silent) => {}
            Ok(FeedOutcome::Quit) => break,
            Err(e) => eprintln!("错误: {e}"),
        }
    }
    Ok(())
}

/// 执行 `.scr` 脚本：每行一条命令，跳过空行与分号注释。
pub fn run_script(mgr: &mut DocumentManager, path: &str) -> Result<(), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("无法读取脚本 `{path}`: {e}"))?;
    let mut state = ShellState::default();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') {
            continue;
        }
        // 脚本里也支持逐点续行；把每行的提示输出到 stdout 便于观察。
        match feed_line(mgr, &mut state, trimmed)
            .map_err(|e| format!("脚本第 {} 行 `{trimmed}`: {e}", i + 1))?
        {
            FeedOutcome::Prompt(prompt) => println!("{prompt}"),
            FeedOutcome::Silent => {}
            FeedOutcome::Quit => break,
        }
    }
    Ok(())
}

/// 喂入一行输入，返回结果提示（Some）或无提示（None）。
///
/// 处理顺序：退出/帮助 → 续接 pending 数值 → 识别新命令。
fn feed_line(
    mgr: &mut DocumentManager,
    state: &mut ShellState,
    line: &str,
) -> Result<FeedOutcome, String> {
    let line = line.trim();
    if line.is_empty() {
        if state.pending.is_some() {
            state.pending = None;
            state.values.clear();
            return Ok(FeedOutcome::Prompt("已取消当前命令".to_string()));
        }
        return Ok(FeedOutcome::Silent);
    }

    // 全局控制命令
    let first = line.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
    if first == "QUIT" || first == "EXIT" {
        return Ok(FeedOutcome::Quit);
    }
    if first == "HELP" || first == "?" {
        print!("{}", help_text());
        return Ok(FeedOutcome::Silent);
    }

    // 正在收集某个数值命令的后续参数
    if let Some(name) = state.pending.clone() {
        let nums = parse_values(line)?;
        state.values.extend(nums);
        return flush_numeric(mgr, state, &name);
    }

    // 新命令：先尝试完整文本解析（如 `LINE 0 0 10 10`）
    match parse_text(line) {
        Ok(cmd) => {
            let result = execute(&cmd, mgr)?;
            println!("{}", result.text);
            Ok(FeedOutcome::Silent)
        }
        Err(_) => {
            // 完整解析失败：可能是数值命令只给了命令名或前几个参数，进入逐点收集
            let canonical = resolve_alias(&first);
            if numeric_prompts(&canonical).is_none() {
                // 非数值命令，把原始解析错误抛给用户
                let err = parse_text(line).unwrap_err();
                return Err(err);
            }
            let nums = parse_values(line.splitn(2, char::is_whitespace).nth(1).unwrap_or(""))?;
            state.pending = Some(canonical.clone());
            state.values = nums;
            flush_numeric(mgr, state, &canonical)
        }
    }
}

/// 收集够数值则构造命令并执行；否则返回下一个提示。
fn flush_numeric(
    mgr: &mut DocumentManager,
    state: &mut ShellState,
    name: &str,
) -> Result<FeedOutcome, String> {
    let prompts = numeric_prompts(name).ok_or_else(|| format!("`{name}` 不是数值命令"))?;
    if state.values.len() >= prompts.len() {
        let values = state.values.clone();
        let cmd = crate::command::build_numeric_command(name, &values)?;
        state.pending = None;
        state.values.clear();
        let result = execute(&cmd, mgr)?;
        println!("{}", result.text);
        return Ok(FeedOutcome::Silent);
    }
    let idx = state.values.len();
    Ok(FeedOutcome::Prompt(format!("{} ({}):", prompts[idx], idx + 1)))
}

/// 解析一行里的数值（支持空格或逗号分隔），空行返回空 vec。
fn parse_values(line: &str) -> Result<Vec<f64>, String> {
    if line.trim().is_empty() {
        return Ok(Vec::new());
    }
    line.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<f64>()
                .map_err(|_| format!("`{s}` 不是有效数值"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_line_full_command() {
        let mut mgr = DocumentManager::new();
        let mut state = ShellState::default();
        mgr.new_document();
        assert!(matches!(
            feed_line(&mut mgr, &mut state, "L 0 0 10 10").unwrap(),
            FeedOutcome::Silent
        ));
        assert_eq!(mgr.active_info().unwrap().entity_count, 1);
    }

    fn prompt_of(outcome: FeedOutcome) -> String {
        match outcome {
            FeedOutcome::Prompt(p) => p,
            other => panic!("期望 Prompt，得到 {other:?}"),
        }
    }

    #[test]
    fn point_by_point_prompt() {
        let mut mgr = DocumentManager::new();
        let mut state = ShellState::default();
        mgr.new_document();
        // 只给命令名 → 进入逐点收集，提示第一项
        let prompt = prompt_of(feed_line(&mut mgr, &mut state, "LINE").unwrap());
        assert!(prompt.contains("第一点 x"));
        let prompt = prompt_of(feed_line(&mut mgr, &mut state, "0 0").unwrap());
        assert!(prompt.contains("第二点 x"));
        assert!(matches!(
            feed_line(&mut mgr, &mut state, "5 5").unwrap(),
            FeedOutcome::Silent
        ));
        assert_eq!(mgr.active_info().unwrap().entity_count, 1);
    }

    #[test]
    fn cancel_pending() {
        let mut mgr = DocumentManager::new();
        let mut state = ShellState::default();
        mgr.new_document();
        feed_line(&mut mgr, &mut state, "CIRCLE").unwrap();
        assert!(prompt_of(feed_line(&mut mgr, &mut state, "").unwrap()).contains("取消"));
        assert!(state.pending.is_none());
    }

    #[test]
    fn quit_is_normal_outcome() {
        let mut mgr = DocumentManager::new();
        let mut state = ShellState::default();
        assert!(matches!(
            feed_line(&mut mgr, &mut state, "QUIT").unwrap(),
            FeedOutcome::Quit
        ));
    }

    #[test]
    fn run_script_file() {
        let mut mgr = DocumentManager::new();
        let path = std::env::temp_dir().join("a11cad_shell_test.scr");
        std::fs::write(&path, "; 注释\nNEW\nL 0 0 1 1\nC 2 2 3\n").unwrap();
        run_script(&mut mgr, path.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(mgr.infos().len(), 1);
        assert_eq!(mgr.active_info().unwrap().entity_count, 2);
    }
}
