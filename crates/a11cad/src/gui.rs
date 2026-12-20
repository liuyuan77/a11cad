//! a11cad 图形界面入口（Tauri 2）。
//!
//! 与 CLI 入口共用 a11cad 库：VERSION、usage()、文档模型均来自 lib.rs。
//! Tauri command 只做薄封装：文件对话框在 GUI 层，业务逻辑转发给 lib，
//! 不在这里重复实现。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use rfd::FileDialog;
use tauri::{Manager, State};

use a11_id::Id;
use a11cad::command::{execute as exec_command, Command};
use a11cad::document::{DocumentInfo, DocumentManager};

/// GUI 全局状态：多文档管理器。
type Docs = Mutex<DocumentManager>;

/// 前端调用：返回版本号（逻辑来自 lib）。
#[tauri::command]
fn version() -> String {
    a11cad::VERSION.to_string()
}

/// 前端调用：返回帮助文本（逻辑来自 lib）。
#[tauri::command]
fn usage() -> String {
    a11cad::usage("a11cad-gui")
}

/// 列出所有图纸，供前端渲染标签页。
#[tauri::command]
fn doc_list(docs: State<'_, Docs>) -> Result<Vec<DocumentInfo>, String> {
    Ok(docs.lock().unwrap().infos())
}

/// 新建图纸（Ctrl+N）：转调统一命令层。
#[tauri::command]
fn doc_new(docs: State<'_, Docs>) -> Result<Vec<DocumentInfo>, String> {
    let mut mgr = docs.lock().unwrap();
    exec_command(&Command::New, &mut mgr)?;
    Ok(mgr.infos())
}

/// 打开 DXF（Ctrl+O）：弹文件对话框（GUI 职责），选中的路径交给命令层执行。
#[tauri::command]
fn doc_open(docs: State<'_, Docs>) -> Result<Vec<DocumentInfo>, String> {
    let Some(path) = FileDialog::new()
        .add_filter("DXF 图纸", &["dxf"])
        .set_title("打开 DXF 图纸")
        .pick_file()
    else {
        // 用户取消。
        return Ok(docs.lock().unwrap().infos());
    };
    let mut mgr = docs.lock().unwrap();
    exec_command(
        &Command::Open { path: path.to_string_lossy().into_owned() },
        &mut mgr,
    )?;
    Ok(mgr.infos())
}

/// 保存（Ctrl+S）：已有路径直接写；未保存过则弹「另存为」。
#[tauri::command]
fn doc_save(docs: State<'_, Docs>) -> Result<Vec<DocumentInfo>, String> {
    let mut mgr = docs.lock().unwrap();
    let Some(id) = mgr.active_id() else {
        return Ok(mgr.infos());
    };
    let needs_save_as = mgr
        .infos()
        .into_iter()
        .find(|d| d.id == id)
        .map(|d| d.path.is_none())
        .unwrap_or(false);

    if needs_save_as {
        let default_name = mgr
            .infos()
            .into_iter()
            .find(|d| d.id == id)
            .map(|d| d.name)
            .unwrap_or_default();
        let Some(path) = FileDialog::new()
            .add_filter("DXF 图纸", &["dxf"])
            .set_title("另存为 DXF 图纸")
            .set_file_name(&default_name)
            .save_file()
        else {
            return Ok(mgr.infos());
        };
        let cmd = Command::SaveAs { id: Some(id), path: path.to_string_lossy().into_owned() };
        exec_command(&cmd, &mut mgr)?;
    } else {
        exec_command(&Command::Save { id: Some(id) }, &mut mgr)?;
    }
    Ok(mgr.infos())
}

/// 全部保存（Ctrl+Shift+S）：有路径的脏图纸直接写；
/// 未保存过的新图纸逐个弹「另存为」，取消则跳过。
#[tauri::command]
fn doc_save_all(docs: State<'_, Docs>) -> Result<Vec<DocumentInfo>, String> {
    let dirty = {
        let mgr = docs.lock().unwrap();
        mgr.dirty_infos()
    };
    for info in dirty {
        let mut mgr = docs.lock().unwrap();
        if info.path.is_some() {
            exec_command(&Command::Save { id: Some(info.id) }, &mut mgr)?;
            continue;
        }
        // 未保存过：释放锁后再弹对话框，避免阻塞其他命令。
        drop(mgr);
        let Some(path) = FileDialog::new()
            .add_filter("DXF 图纸", &["dxf"])
            .set_title("另存为 DXF 图纸")
            .set_file_name(&info.name)
            .save_file()
        else {
            continue;
        };
        let cmd = Command::SaveAs { id: Some(info.id), path: path.to_string_lossy().into_owned() };
        exec_command(&cmd, &mut docs.lock().unwrap())?;
    }
    Ok(docs.lock().unwrap().infos())
}

/// 切换活动图纸：转调统一命令层。
#[tauri::command]
fn doc_switch(docs: State<'_, Docs>, id: Id) -> Result<Vec<DocumentInfo>, String> {
    let mut mgr = docs.lock().unwrap();
    exec_command(&Command::Activate { id }, &mut mgr)?;
    Ok(mgr.infos())
}

/// 关闭图纸：转调统一命令层。
#[tauri::command]
fn doc_close(docs: State<'_, Docs>, id: Id) -> Result<Vec<DocumentInfo>, String> {
    let mut mgr = docs.lock().unwrap();
    exec_command(&Command::Close { id: Some(id) }, &mut mgr)?;
    Ok(mgr.infos())
}

/// 前端命令面板：提交一行文本命令，转调统一命令层。
#[tauri::command]
fn exec_text(docs: State<'_, Docs>, text: String) -> Result<String, String> {
    let cmd = a11cad::command::parse_text(&text)?;
    let mut mgr = docs.lock().unwrap();
    let result = exec_command(&cmd, &mut mgr)?;
    Ok(result.text)
}

fn main() {
    tauri::Builder::default()
        .manage(Docs::new(DocumentManager::new()))
        .invoke_handler(tauri::generate_handler![
            version,
            usage,
            doc_list,
            doc_new,
            doc_open,
            doc_save,
            doc_save_all,
            doc_switch,
            doc_close,
            exec_text,
        ])
        .setup(|app| {
            // 预留：后续在此初始化画布与实体渲染（来自 lib 的实体模块）。
            let _ = app.get_webview_window("main");
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("a11cad GUI 启动失败");
}
