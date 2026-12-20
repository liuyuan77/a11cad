//! HTTP 接口（axum）。
//!
//! 把核心库的文档/实体能力暴露为 REST 端点。对象层次参考公开的
//! AutoCAD VBA/ActiveX 对象模型（Application → Documents → Document →
//! ModelSpace → Entity）做功能映射，但路径、JSON 结构与实现全部自行设计，
//! 属于独立实现，不复制任何受版权保护的表达。
//!
//! 路由与对象模型的对应关系：
//! - `Application`        → `GET /api/version`、`GET /api/application`
//! - `Documents` 集合     → `GET/POST /api/documents`、`POST /api/documents/open`
//! - `Document` 对象      → `GET /api/documents/{id}`、`activate`、`save`、`saveas`、`DELETE`
//! - `ModelSpace` 集合    → `GET /api/documents/{id}/modelspace`、`POST .../entities`
//! - `Entity` 对象        → `GET/DELETE /api/documents/{id}/modelspace/{index}`
//! - 统一命令层           → `POST /api/command`（与 CLI / GUI / shell 共用命令语义）
//!
//! 文档 id 使用 a11-id 的 `Id`（kind = Plan），线上形状为 base64 字符串，
//! 服务端同时接受十进制串；图元仍使用数组下标 `index`。
//!
//! 原有 REST 端点与 `/api/command` 都转调同一个 `command::execute`，
//! 命令语义（新建/打开/保存/绘图/查询）只在命令层定义一次。

use std::sync::{Arc, Mutex};

use a11_id::Id;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::command::{execute as exec_command, Command, CommandResult};
use crate::document::{DocumentInfo, DocumentManager};
use crate::entity::Entity;
use crate::objects::Application;
use crate::VERSION;

/// 共享状态：整个服务进程持有同一个文档管理器。
pub type AppState = Arc<Mutex<DocumentManager>>;

/// 统一错误响应。
#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: String,
}

impl ApiError {
    fn not_found(msg: impl Into<String>) -> Self {
        Self { error: msg.into() }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (StatusCode::BAD_REQUEST, Json(self)).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

/// 从命令结果里取结构化数据（对象方法返回的摘要/列表）。
fn command_data(result: CommandResult) -> ApiResult<serde_json::Value> {
    result
        .data
        .ok_or_else(|| ApiError::not_found("命令未返回数据"))
}

/// 应用信息（对应 Application 根对象的只读属性）。
#[derive(Debug, Serialize)]
pub struct ApplicationInfo {
    pub product: &'static str,
    pub version: &'static str,
    pub active_document: Option<DocumentInfo>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRequest {
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct SaveAsRequest {
    pub path: String,
}

/// 统一命令请求：直接提交命令枚举（结构化），或提交一行文本命令。
/// 两者互斥，优先用 `command`。
#[derive(Debug, Deserialize)]
pub struct CommandRequest {
    pub command: Option<Command>,
    pub text: Option<String>,
}

/// 构造路由。调用方持有返回的 Router 并交给 axum::serve。
pub fn router() -> Router {
    let state: AppState = Arc::new(Mutex::new(DocumentManager::new()));
    router_with_state(state)
}

/// 用指定状态构造路由（便于测试注入）。
pub fn router_with_state(state: AppState) -> Router {
    Router::new()
        .route("/api/version", get(version))
        .route("/api/application", get(application))
        .route("/api/command", post(run_command))
        .route("/api/documents", get(list_documents).post(new_document))
        .route("/api/documents/open", post(open_document))
        .route("/api/documents/saveall", post(save_all))
        .route(
            "/api/documents/{id}",
            get(get_document).delete(close_document),
        )
        .route("/api/documents/{id}/activate", post(activate_document))
        .route("/api/documents/{id}/save", post(save_document))
        .route("/api/documents/{id}/saveas", post(save_as_document))
        .route(
            "/api/documents/{id}/modelspace",
            get(list_entities).post(add_entity),
        )
        .route(
            "/api/documents/{id}/modelspace/{index}",
            get(get_entity).delete(delete_entity),
        )
        .with_state(state)
}

// ---- Application ----

async fn version() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "product": "a11cad", "version": VERSION }))
}

async fn application(State(state): State<AppState>) -> Json<ApplicationInfo> {
    let mut mgr = state.lock().unwrap();
    Json(ApplicationInfo {
        product: "a11cad",
        version: VERSION,
        active_document: Application::new(&mut mgr).active_info(),
    })
}

/// 统一命令入口：结构化命令或文本命令，都转调同一执行器。
/// 这是与 CLI / GUI / shell 共用的命令语义，避免各端点各写一套。
async fn run_command(
    State(state): State<AppState>,
    Json(req): Json<CommandRequest>,
) -> ApiResult<Json<CommandResult>> {
    let cmd = match (req.command, req.text) {
        (Some(cmd), _) => cmd,
        (None, Some(text)) => {
            crate::command::parse_text(&text).map_err(ApiError::not_found)?
        }
        (None, None) => {
            return Err(ApiError::not_found("需要 command 或 text 字段"));
        }
    };
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&cmd, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(result))
}

// ---- Documents 集合 ----

async fn list_documents(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::ListDocs, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn new_document(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::New, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn open_document(
    State(state): State<AppState>,
    Json(req): Json<OpenRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::Open { path: req.path }, &mut mgr)
        .map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn save_all(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::SaveAll, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

// ---- Document 对象 ----

async fn get_document(
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    // 纯查询：直接用对象句柄读取（对象方法 is 唯一真源）。
    let doc = Application::new(&mut mgr)
        .documents()
        .item(id)
        .ok_or_else(|| ApiError::not_found(format!("图纸 id {id} 不存在")))?;
    Ok(Json(serde_json::to_value(doc.info().map_err(ApiError::not_found)?).unwrap()))
}

async fn activate_document(
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::Activate { id }, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn save_document(
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&Command::Save { id: Some(id) }, &mut mgr)
        .map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn save_as_document(
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Json(req): Json<SaveAsRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mgr = state.lock().unwrap();
    let result = exec_command(
        &Command::SaveAs { id: Some(id), path: req.path },
        &mut mgr,
    )
    .map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

async fn close_document(
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> ApiResult<StatusCode> {
    let mut mgr = state.lock().unwrap();
    exec_command(&Command::Close { id: Some(id) }, &mut mgr).map_err(ApiError::not_found)?;
    Ok(StatusCode::NO_CONTENT)
}

// ---- ModelSpace 集合 ----

async fn list_entities(
    State(state): State<AppState>,
    Path(id): Path<Id>,
) -> ApiResult<Json<Vec<Entity>>> {
    let mut mgr = state.lock().unwrap();
    let doc = Application::new(&mut mgr)
        .documents()
        .item(id)
        .ok_or_else(|| ApiError::not_found(format!("图纸 id {id} 不存在")))?;
    Ok(Json(doc.modelspace().entities().map_err(ApiError::not_found)?))
}

async fn add_entity(
    State(state): State<AppState>,
    Path(id): Path<Id>,
    Json(entity): Json<Entity>,
) -> ApiResult<Json<serde_json::Value>> {
    // 转调统一命令对象编码，与其他入口共用同一条「添加图元」语义。
    let cmd = Command::AddEntity { id: Some(id), entity };
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&cmd, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

// ---- Entity 对象 ----

async fn get_entity(
    State(state): State<AppState>,
    Path((id, index)): Path<(Id, usize)>,
) -> ApiResult<Json<Entity>> {
    let mut mgr = state.lock().unwrap();
    let doc = Application::new(&mut mgr)
        .documents()
        .item(id)
        .ok_or_else(|| ApiError::not_found(format!("图纸 id {id} 不存在")))?;
    let mut ms = doc.modelspace();
    let ent = ms
        .item(index)
        .ok_or_else(|| ApiError::not_found(format!("图元下标 {index} 越界")))?;
    Ok(Json(ent.get().map_err(ApiError::not_found)?))
}

async fn delete_entity(
    State(state): State<AppState>,
    Path((id, index)): Path<(Id, usize)>,
) -> ApiResult<Json<serde_json::Value>> {
    let cmd = Command::DeleteEntity { id: Some(id), index };
    let mut mgr = state.lock().unwrap();
    let result = exec_command(&cmd, &mut mgr).map_err(ApiError::not_found)?;
    Ok(Json(command_data(result)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn router_builds() {
        let _ = router();
    }
}
