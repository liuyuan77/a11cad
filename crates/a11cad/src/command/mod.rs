//! 统一命令层。
//!
//! 所有入口（CLI / HTTP / GUI / 交互式 shell / .scr 脚本）共用这里定义的
//! 命令动词、参数解析与执行逻辑，避免命令式接口重复建设。
//!
//! 分工：
//! - **对象（`objects` 模块）是唯一真源**：Document / ModelSpace / Entity 各自
//!   拥有自己的方法（新建 / 修改 / 删除 / 查询）；
//! - 本模块是**薄编码层**：把命令翻译成「在哪个对象上调哪个方法」，经句柄
//!   链式委派给对象，再做统一回显；不直接实现业务语义；
//! - 各入口只做输入适配：文本解析（CLI/HTTP/shell）、前端构造（GUI），
//!   最终都汇入 [`execute`]。
//!
//! 因此：`L 0 0 10 10`、`POST /api/command`、GUI 的「直线」按钮，三者都只是
//! `ModelSpace.add_line(...)` 的不同写法。
//!
//! 命令名（LINE / OPEN / SAVE 等）是功能性事实，不受版权保护；本模块只借鉴
//! 命令词汇与层次，不接触任何受版权保护的实现表达，符合 Clean Room / MIT 路线。

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use a11_id::Id;

use crate::document::DocumentManager;
use crate::entity::Entity;
use crate::objects::{Application, DocumentRef};
use crate::VERSION;

/// 统一命令枚举：每条命令的语义只在这里定义一次。
///
/// 同时可从 JSON 构造（`{"cmd":"Line","x1":0,...}`），供结构化客户端使用；
/// 文本入口则经 [`parse_text`] 转成同一枚举。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd")]
pub enum Command {
    // ---- 文档类 ----
    /// 新建图纸。
    New,
    /// 打开 DXF；`path` 可含空格。
    Open { path: String },
    /// 保存；`id` 为 None 表示活动图纸。
    Save { id: Option<Id> },
    /// 另存为；`id` 为 None 表示活动图纸。
    SaveAs { id: Option<Id>, path: String },
    /// 保存所有脏图纸。
    SaveAll,
    /// 关闭图纸；`id` 为 None 表示活动图纸。
    Close { id: Option<Id> },
    /// 切换活动图纸（需明确 id，文本入口不支持）。
    Activate { id: Id },

    // ---- 绘图类（作用于活动图纸）----
    Point { x: f64, y: f64 },
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Arc { cx: f64, cy: f64, r: f64, start: f64, end: f64 },

    // ---- 实体操作（供 HTTP/GUI 转调）----
    /// 向指定图纸添加图元；`id` 为 None 表示活动图纸。
    AddEntity { id: Option<Id>, entity: Entity },
    /// 删除图元；`id` 为 None 表示活动图纸。
    DeleteEntity { id: Option<Id>, index: usize },

    // ---- 查询类 ----
    ListDocs,
    ListEntities { id: Option<Id> },
    Version,
}

/// 统一命令结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandResult {
    /// 纯文本回显，供命令行 / shell 显示。
    pub text: String,
    /// 结构化结果，供 HTTP / GUI 使用。
    pub data: Option<Value>,
}

impl CommandResult {
    fn text(text: impl Into<String>) -> Self {
        Self { text: text.into(), data: None }
    }

    fn with_data(text: impl Into<String>, data: Value) -> Self {
        Self { text: text.into(), data: Some(data) }
    }
}

fn info_value(info: crate::document::DocumentInfo) -> Value {
    serde_json::to_value(info).unwrap_or(Value::Null)
}

/// 按显式 id 取图纸对象；未指定时回退到活动图纸。
///
/// 这是命令层唯一需要「定位对象」的地方：拿到 [`DocumentRef`] 后，后续全部
/// 通过对象方法（save / modelspace / modify / delete）完成，命令层不碰存储。
fn target_doc<'a>(mgr: &'a mut DocumentManager, id: Option<Id>) -> Result<DocumentRef<'a>, String> {
    if let Some(id) = id {
        Application::new(mgr).documents().item(id).ok_or_else(|| {
            format!("图纸 id {id} 不存在")
        })
    } else {
        Application::new(mgr)
            .active_document()
            .ok_or_else(|| "没有活动图纸，请先执行 NEW 或 OPEN".to_string())
    }
}

/// 统一执行器：把命令翻译成对象方法调用，所有入口最终都调用这里。
pub fn execute(cmd: &Command, mgr: &mut DocumentManager) -> Result<CommandResult, String> {
    match cmd {
        // ---- Documents 集合对象 ----
        Command::New => {
            let doc = Application::new(mgr).documents().add();
            let info = doc.info()?;
            Ok(CommandResult::with_data(
                format!("已新建图纸 {}", info.name),
                info_value(info),
            ))
        }
        Command::Open { path } => {
            let doc = Application::new(mgr).documents().open(path)?;
            let info = doc.info()?;
            Ok(CommandResult::with_data(
                format!("已打开 {}", info.name),
                info_value(info),
            ))
        }
        Command::SaveAll => {
            let names = Application::new(mgr).documents().save_all()?;
            Ok(CommandResult::with_data(
                format!("已保存 {} 张图纸", names.len()),
                json!(names),
            ))
        }
        Command::ListDocs => {
            let infos = Application::new(mgr).documents().infos();
            Ok(CommandResult::with_data(
                format!("共 {} 张图纸", infos.len()),
                json!(infos),
            ))
        }

        // ---- Document 对象 ----
        Command::Save { id } => {
            let mut doc = target_doc(mgr, *id)?;
            doc.save()?;
            let info = doc.info()?;
            Ok(CommandResult::with_data(
                format!("已保存 {}", info.name),
                info_value(info),
            ))
        }
        Command::SaveAs { id, path } => {
            let mut doc = target_doc(mgr, *id)?;
            doc.save_as(path)?;
            let info = doc.info()?;
            Ok(CommandResult::with_data(
                format!("已另存为 {}", info.name),
                info_value(info),
            ))
        }
        Command::Close { id } => {
            target_doc(mgr, *id)?.close()?;
            Ok(CommandResult::text("已关闭图纸"))
        }
        Command::Activate { id } => {
            let mut doc = target_doc(mgr, Some(*id))?;
            doc.activate()?;
            let info = doc.info()?;
            Ok(CommandResult::with_data(
                format!("已切换到 {}", info.name),
                info_value(info),
            ))
        }

        // ---- ModelSpace 对象（作用于活动图纸）----
        Command::Point { x, y } => {
            let doc = target_doc(mgr, None)?;
            doc.modelspace().add_point(*x, *y)?;
            Ok(CommandResult::text(format!("已添加点 ({x}, {y})")))
        }
        Command::Line { x1, y1, x2, y2 } => {
            let doc = target_doc(mgr, None)?;
            doc.modelspace().add_line(*x1, *y1, *x2, *y2)?;
            Ok(CommandResult::text(format!(
                "已添加直线 ({x1}, {y1}) - ({x2}, {y2})"
            )))
        }
        Command::Circle { cx, cy, r } => {
            let doc = target_doc(mgr, None)?;
            doc.modelspace().add_circle(*cx, *cy, *r)?;
            Ok(CommandResult::text(format!(
                "已添加圆 中心 ({cx}, {cy}) 半径 {r}"
            )))
        }
        Command::Arc { cx, cy, r, start, end } => {
            let doc = target_doc(mgr, None)?;
            doc.modelspace().add_arc(*cx, *cy, *r, *start, *end)?;
            Ok(CommandResult::text(format!(
                "已添加圆弧 中心 ({cx}, {cy}) 半径 {r} 角度 {start}~{end}"
            )))
        }
        Command::AddEntity { id, entity } => {
            let doc_id = target_doc(mgr, *id)?.id();
            let kind = entity.kind();
            {
                let doc = Application::new(mgr).documents().item(doc_id).unwrap();
                doc.modelspace().add_entity(entity.clone())?;
            }
            let info = Application::new(mgr)
                .documents()
                .item(doc_id)
                .and_then(|d| d.info().ok())
                .ok_or_else(|| "图纸已不存在")?;
            Ok(CommandResult::with_data(
                format!("已添加图元 {kind:?}"),
                info_value(info),
            ))
        }
        Command::ListEntities { id } => {
            let doc = target_doc(mgr, *id)?;
            let entities = doc.modelspace().entities()?;
            Ok(CommandResult::with_data(
                format!("共 {} 个图元", entities.len()),
                json!(entities),
            ))
        }

        // ---- Entity 对象 ----
        Command::DeleteEntity { id, index } => {
            // 先记下目标图纸 id（modelspace() 会消费 doc 句柄），
            // 删除后重新取摘要，保证 id 为 None 时也能拿到活动图纸。
            let doc_id = target_doc(mgr, *id)?.id();
            {
                let doc = Application::new(mgr).documents().item(doc_id).unwrap();
                let mut ms = doc.modelspace();
                let mut ent = ms
                    .item(*index)
                    .ok_or_else(|| format!("图元下标 {index} 越界"))?;
                ent.delete()?;
            }
            let info = Application::new(mgr)
                .documents()
                .item(doc_id)
                .and_then(|d| d.info().ok());
            Ok(CommandResult::with_data(
                format!("已删除图元 {index}"),
                json!(info),
            ))
        }

        // ---- Application 对象 ----
        Command::Version => Ok(CommandResult::with_data(
            format!("a11cad {VERSION}"),
            json!({ "version": VERSION }),
        )),
    }
}

// ---- 命令规格与别名 ----

/// 命令规格：规范名、别名、说明。帮助文本与别名解析共用这一份表。
pub struct CommandSpec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub usage: &'static str,
    pub desc: &'static str,
}

pub const SPECS: &[CommandSpec] = &[
    CommandSpec { name: "NEW", aliases: &["N"], usage: "NEW", desc: "新建图纸" },
    CommandSpec { name: "OPEN", aliases: &["OP"], usage: "OPEN <路径>", desc: "打开 DXF" },
    CommandSpec { name: "SAVE", aliases: &["S"], usage: "SAVE", desc: "保存活动图纸" },
    CommandSpec { name: "SAVEAS", aliases: &["SA"], usage: "SAVEAS <路径>", desc: "另存活动图纸" },
    CommandSpec { name: "SAVEALL", aliases: &[], usage: "SAVEALL", desc: "保存全部脏图纸" },
    CommandSpec { name: "CLOSE", aliases: &[], usage: "CLOSE", desc: "关闭活动图纸" },
    CommandSpec { name: "POINT", aliases: &["PO"], usage: "POINT <x> <y>", desc: "画点" },
    CommandSpec { name: "LINE", aliases: &["L"], usage: "LINE <x1> <y1> <x2> <y2>", desc: "画直线" },
    CommandSpec { name: "CIRCLE", aliases: &["C", "CI"], usage: "CIRCLE <cx> <cy> <r>", desc: "画圆" },
    CommandSpec { name: "ARC", aliases: &["A"], usage: "ARC <cx> <cy> <r> <start> <end>", desc: "画圆弧" },
    CommandSpec { name: "LISTDOCS", aliases: &["LS"], usage: "LISTDOCS", desc: "列出图纸" },
    CommandSpec { name: "LISTENTITIES", aliases: &["LE"], usage: "LISTENTITIES", desc: "列出活动图纸图元" },
    CommandSpec { name: "VERSION", aliases: &["V"], usage: "VERSION", desc: "显示版本" },
];

/// 把别名解析为规范名（大写）。未命中则原样返回大写形式。
pub fn resolve_alias(name: &str) -> String {
    let upper = name.to_ascii_uppercase();
    for spec in SPECS {
        if spec.name == upper || spec.aliases.iter().any(|a| *a == upper) {
            return spec.name.to_string();
        }
    }
    upper
}

/// 统一帮助文本，CLI / shell / usage() 共用。
pub fn help_text() -> String {
    let mut out = String::from("命令（别名见括号）：\n");
    for spec in SPECS {
        let alias = if spec.aliases.is_empty() {
            String::new()
        } else {
            format!(" ({})", spec.aliases.join(", "))
        };
        out.push_str(&format!("  {:<34}{}{}\n", spec.usage, spec.desc, alias));
    }
    out.push_str("  HELP                              显示本帮助\n");
    out.push_str("  QUIT / EXIT                       退出 shell（仅 shell）");
    out
}

// ---- 文本解析 ----

fn split_first(input: &str) -> Option<(&str, &str)> {
    let mut it = input.splitn(2, char::is_whitespace);
    let first = it.next()?;
    if first.is_empty() {
        return None;
    }
    Some((first, it.next().unwrap_or("")))
}

fn parse_nums(args: &[&str], expected: usize, name: &str) -> Result<Vec<f64>, String> {
    if args.len() != expected {
        return Err(format!(
            "{name} 需要 {expected} 个数值参数，收到 {} 个",
            args.len()
        ));
    }
    args.iter()
        .map(|s| {
            s.parse::<f64>()
                .map_err(|_| format!("{name} 参数 `{s}` 不是有效数值"))
        })
        .collect()
}

fn no_args(args: &[&str], name: &str) -> Result<(), String> {
    if args.is_empty() {
        Ok(())
    } else {
        Err(format!("{name} 不接受参数"))
    }
}

fn path_arg(args: &[&str], name: &str) -> Result<String, String> {
    if args.is_empty() {
        Err(format!("{name} 需要路径参数"))
    } else {
        Ok(args.join(" "))
    }
}

/// 数值命令的逐项提示标签（shell 与 parse_text 共用）。
/// 返回 None 表示不是数值命令（如 OPEN / SAVE）。
pub fn numeric_prompts(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "POINT" => Some(&["指定点 x", "指定点 y"]),
        "LINE" => Some(&["第一点 x", "第一点 y", "第二点 x", "第二点 y"]),
        "CIRCLE" => Some(&["圆心 x", "圆心 y", "半径 r"]),
        "ARC" => Some(&["圆心 x", "圆心 y", "半径 r", "起始角", "结束角"]),
        _ => None,
    }
}

/// 从规范名与已收集的数值构造 Command。
/// 文本解析与 shell 逐点输入共用这一份构造逻辑。
pub fn build_numeric_command(name: &str, v: &[f64]) -> Result<Command, String> {
    let expect = numeric_prompts(name).map(|p| p.len()).unwrap_or(0);
    if v.len() != expect {
        return Err(format!(
            "{name} 需要 {expect} 个数值参数，收到 {} 个",
            v.len()
        ));
    }
    Ok(match name {
        "POINT" => Command::Point { x: v[0], y: v[1] },
        "LINE" => Command::Line { x1: v[0], y1: v[1], x2: v[2], y2: v[3] },
        "CIRCLE" => Command::Circle { cx: v[0], cy: v[1], r: v[2] },
        "ARC" => Command::Arc { cx: v[0], cy: v[1], r: v[2], start: v[3], end: v[4] },
        other => return Err(format!("`{other}` 不是数值命令")),
    })
}

/// 解析一行文本命令为统一 Command。
///
/// 支持别名；路径参数可含空格（会合并剩余 token）；数值参数严格校验个数。
pub fn parse_text(input: &str) -> Result<Command, String> {
    let (name, rest) = split_first(input.trim()).ok_or("空命令")?;
    let canonical = resolve_alias(name);
    let args: Vec<&str> = rest.split_whitespace().collect();

    match canonical.as_str() {
        "NEW" => { no_args(&args, "NEW")?; Ok(Command::New) }
        "OPEN" => Ok(Command::Open { path: path_arg(&args, "OPEN")? }),
        "SAVE" => { no_args(&args, "SAVE")?; Ok(Command::Save { id: None }) }
        "SAVEAS" => Ok(Command::SaveAs { id: None, path: path_arg(&args, "SAVEAS")? }),
        "SAVEALL" => { no_args(&args, "SAVEALL")?; Ok(Command::SaveAll) }
        "CLOSE" => { no_args(&args, "CLOSE")?; Ok(Command::Close { id: None }) }
        "POINT" | "LINE" | "CIRCLE" | "ARC" => {
            let n = parse_nums(&args, numeric_prompts(&canonical).unwrap().len(), &canonical)?;
            build_numeric_command(&canonical, &n)
        }
        "LISTDOCS" => { no_args(&args, "LISTDOCS")?; Ok(Command::ListDocs) }
        "LISTENTITIES" => { no_args(&args, "LISTENTITIES")?; Ok(Command::ListEntities { id: None }) }
        "VERSION" => { no_args(&args, "VERSION")?; Ok(Command::Version) }
        other => Err(format!("未知命令 `{other}`，输入 HELP 查看可用命令")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_resolves() {
        assert_eq!(resolve_alias("l"), "LINE");
        assert_eq!(resolve_alias("Ci"), "CIRCLE");
        assert_eq!(resolve_alias("saveall"), "SAVEALL");
    }

    #[test]
    fn parse_text_line_and_circle() {
        match parse_text("L 0 0 10 10").unwrap() {
            Command::Line { x1, y1, x2, y2 } => {
                assert_eq!((x1, y1, x2, y2), (0.0, 0.0, 10.0, 10.0));
            }
            other => panic!("期望 Line，得到 {other:?}"),
        }
        match parse_text("circle 3 4 2.5").unwrap() {
            Command::Circle { cx, cy, r } => {
                assert_eq!((cx, cy, r), (3.0, 4.0, 2.5));
            }
            other => panic!("期望 Circle，得到 {other:?}"),
        }
    }

    #[test]
    fn path_with_spaces() {
        match parse_text("OPEN C:/my docs/plot.dxf").unwrap() {
            Command::Open { path } => assert_eq!(path, "C:/my docs/plot.dxf"),
            other => panic!("期望 Open，得到 {other:?}"),
        }
    }

    #[test]
    fn execute_line_requires_active_doc() {
        let mut mgr = DocumentManager::new();
        let cmd = parse_text("LINE 0 0 1 1").unwrap();
        assert!(execute(&cmd, &mut mgr).is_err());
        mgr.new_document();
        assert!(execute(&cmd, &mut mgr).is_ok());
        assert_eq!(mgr.active_info().unwrap().entity_count, 1);
    }

    #[test]
    fn structured_from_json() {
        let cmd: Command =
            serde_json::from_str(r#"{"cmd":"Line","x1":0,"y1":0,"x2":5,"y2":5}"#).unwrap();
        assert!(matches!(cmd, Command::Line { .. }));
    }
}
