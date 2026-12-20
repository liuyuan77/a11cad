//! 文档模型：管理多张图纸的打开、新建、保存与脏标记。
//!
//! 这类逻辑放在核心库，CLI 与 GUI 共用；GUI 只做命令薄封装，
//! 不在这里重复实现。保存格式使用最小 DXF R12（见 dxf 模块）。
//!
//! 文档 id 使用共享库 a11-id 的 `Id`（kind = `Plan`，`0x1001`，a11cad 专用隔离段），
//! 线上形状为 base64 字符串；删除文档不会导致其他文档的 id 变化。

use std::path::{Path, PathBuf};

use a11_id::{Id, IdKind, TimeId};
use serde::Serialize;

use crate::entity::Entity;

/// 单张图纸。
#[derive(Debug, Clone)]
pub struct Document {
    /// 稳定 id（a11-id 生成，kind = Plan）。
    pub id: Id,
    /// 显示名（未保存时为 "未命名-1" 之类）。
    pub name: String,
    /// 磁盘路径；未保存过为 None。
    pub path: Option<PathBuf>,
    /// 当前图元列表。
    pub entities: Vec<Entity>,
    /// 是否有未保存的修改。
    pub dirty: bool,
}

impl Document {
    /// 新建一张空图纸。
    pub fn new(id: Id, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            path: None,
            entities: Vec::new(),
            dirty: false,
        }
    }

    /// 从 DXF 文件加载一张图纸。
    pub fn open(id: Id, path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let entities = crate::dxf::read(path)?;
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        Ok(Self {
            id,
            name,
            path: Some(path.to_path_buf()),
            entities,
            dirty: false,
        })
    }

    /// 保存到指定路径（覆盖写）。
    pub fn save_as(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        let path = path.as_ref();
        crate::dxf::write(path, &self.entities)?;
        self.path = Some(path.to_path_buf());
        self.name = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.name.clone());
        self.dirty = false;
        Ok(())
    }

    /// 保存到已有路径；未保存过则返回错误（调用方应先走「另存为」）。
    pub fn save(&mut self) -> Result<(), String> {
        let Some(path) = self.path.clone() else {
            return Err(format!("图纸「{}」尚未保存过，请使用「另存为」", self.name));
        };
        self.save_as(path)
    }
}

/// 传给前端显示的图纸摘要（避免把整个实体列表序列化过去）。
#[derive(Debug, Clone, Serialize)]
pub struct DocumentInfo {
    /// 稳定 id，序列化为 base64 字符串。
    pub id: Id,
    pub name: String,
    pub path: Option<String>,
    pub dirty: bool,
    pub entity_count: usize,
}

/// 多文档管理器（GUI 用 tauri::State 持有）。
#[derive(Debug, Default)]
pub struct DocumentManager {
    /// 文档按创建顺序存放；id 与下标解耦，删除不引起重编号。
    docs: Vec<Document>,
    active: Option<Id>,
    /// 仅用于「未命名-N」显示名，与 id 无关。
    new_counter: usize,
    /// id 发号器（时间 + Plan kind）。
    ids: TimeId,
}

impl DocumentManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// 按 id 查找文档下标。
    fn position(&self, id: Id) -> Result<usize, String> {
        self.docs
            .iter()
            .position(|d| d.id == id)
            .ok_or_else(|| format!("图纸 id {id} 不存在"))
    }

    /// 新建图纸并设为活动，返回其 id。
    pub fn new_document(&mut self) -> Id {
        self.new_counter += 1;
        let id = self.ids.next_id(IdKind::Plan);
        let name = format!("未命名-{}", self.new_counter);
        self.docs.push(Document::new(id, name));
        self.active = Some(id);
        id
    }

    /// 打开 DXF 并设为活动，返回其 id。
    pub fn open_document(&mut self, path: impl AsRef<Path>) -> Result<Id, String> {
        let id = self.ids.next_id(IdKind::Plan);
        let doc = Document::open(id, path)?;
        self.docs.push(doc);
        self.active = Some(id);
        Ok(id)
    }

    /// 当前活动图纸 id。
    pub fn active_id(&self) -> Option<Id> {
        self.active
    }

    /// 切换活动图纸。
    pub fn set_active(&mut self, id: Id) -> Result<(), String> {
        self.position(id)?;
        self.active = Some(id);
        Ok(())
    }

    /// 关闭一张图纸。
    /// 若关闭的是活动图纸，则把活动项切到剩余列表的第一张。
    pub fn close(&mut self, id: Id) -> Result<(), String> {
        let pos = self.position(id)?;
        self.docs.remove(pos);
        if self.active == Some(id) {
            self.active = self.docs.first().map(|d| d.id);
        }
        Ok(())
    }

    /// 保存指定图纸到新路径（另存为）。
    pub fn save_as(&mut self, id: Id, path: impl AsRef<Path>) -> Result<(), String> {
        let pos = self.position(id)?;
        self.docs[pos].save_as(path)
    }

    /// 保存指定图纸到已有路径。
    pub fn save(&mut self, id: Id) -> Result<(), String> {
        let pos = self.position(id)?;
        self.docs[pos].save()
    }

    /// 保存所有脏图纸（只保存已有路径的；未保存过的由调用方单独处理）。
    /// 返回成功保存的图纸名列表。
    pub fn save_all(&mut self) -> Result<Vec<String>, String> {
        let mut saved = Vec::new();
        for doc in self.docs.iter_mut() {
            if !doc.dirty {
                continue;
            }
            if doc.path.is_some() {
                doc.save()?;
                saved.push(doc.name.clone());
            }
            // 未保存过的新图纸跳过（GUI 层可用另存为逐个处理）。
        }
        Ok(saved)
    }

    /// 所有脏图纸的摘要（含未保存过的），供 GUI 逐个「另存为」。
    pub fn dirty_infos(&self) -> Vec<DocumentInfo> {
        self.docs
            .iter()
            .filter(|d| d.dirty)
            .map(|d| self.info_of(d))
            .collect()
    }

    /// 全部图纸摘要，供前端渲染标签页。
    pub fn infos(&self) -> Vec<DocumentInfo> {
        self.docs.iter().map(|d| self.info_of(d)).collect()
    }

    fn info_of(&self, d: &Document) -> DocumentInfo {
        DocumentInfo {
            id: d.id,
            name: d.name.clone(),
            path: d.path.as_ref().map(|p| p.display().to_string()),
            dirty: d.dirty,
            entity_count: d.entities.len(),
        }
    }

    /// 标记某图纸为已修改（画布编辑时调用）。
    pub fn mark_dirty(&mut self, id: Id) -> Result<(), String> {
        let pos = self.position(id)?;
        self.docs[pos].dirty = true;
        Ok(())
    }

    /// 单张图纸摘要（对应 Document 对象的基本属性）。
    pub fn info(&self, id: Id) -> Result<DocumentInfo, String> {
        let pos = self.position(id)?;
        Ok(self.info_of(&self.docs[pos]))
    }

    /// 活动图纸摘要；无活动图纸时返回 None。
    pub fn active_info(&self) -> Option<DocumentInfo> {
        self.active
            .and_then(|id| self.docs.iter().find(|d| d.id == id))
            .map(|d| self.info_of(d))
    }

    /// 向指定图纸的模型空间添加一个图元，并标记已修改。
    /// 对应 AutoCAD 对象模型的 ModelSpace.AddLine/AddCircle 等。
    pub fn add_entity(&mut self, id: Id, entity: Entity) -> Result<(), String> {
        let pos = self.position(id)?;
        self.docs[pos].entities.push(entity);
        self.docs[pos].dirty = true;
        Ok(())
    }

    /// 列出指定图纸模型空间的全部图元。
    pub fn entities(&self, id: Id) -> Result<Vec<Entity>, String> {
        let pos = self.position(id)?;
        Ok(self.docs[pos].entities.clone())
    }

    /// 取指定图纸模型空间中的一个图元（ModelSpace.Item(index)）。
    pub fn entity_at(&self, id: Id, index: usize) -> Result<Entity, String> {
        let pos = self.position(id)?;
        self.docs[pos]
            .entities
            .get(index)
            .cloned()
            .ok_or_else(|| format!("图元下标 {index} 越界"))
    }

    /// 删除指定图纸模型空间中的一个图元（Entity.Delete），并标记已修改。
    pub fn delete_entity(&mut self, id: Id, index: usize) -> Result<(), String> {
        let pos = self.position(id)?;
        let doc = &mut self.docs[pos];
        if index >= doc.entities.len() {
            return Err(format!("图元下标 {index} 越界"));
        }
        doc.entities.remove(index);
        doc.dirty = true;
        Ok(())
    }

    /// 替换指定图纸模型空间中的一个图元（Entity.Modify），并标记已修改。
    pub fn replace_entity(&mut self, id: Id, index: usize, entity: Entity) -> Result<(), String> {
        let pos = self.position(id)?;
        let doc = &mut self.docs[pos];
        let slot = doc
            .entities
            .get_mut(index)
            .ok_or_else(|| format!("图元下标 {index} 越界"))?;
        *slot = entity;
        doc.dirty = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_save_roundtrip() {
        let mut mgr = DocumentManager::new();
        let id = mgr.new_document();
        let path = std::env::temp_dir().join("a11cad_doc_test.dxf");
        mgr.save_as(id, &path).unwrap();
        let back = Document::open(Id::from_raw(1), &path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(back.path.is_some());
        assert!(back.entities.is_empty());
        assert!(!back.dirty);
    }

    #[test]
    fn ids_are_stable_after_close() {
        let mut mgr = DocumentManager::new();
        let a = mgr.new_document();
        let b = mgr.new_document();
        let c = mgr.new_document();
        mgr.close(b).unwrap();
        // 关闭中间文档后，其余 id 不变。
        assert!(mgr.info(a).is_ok());
        assert!(mgr.info(c).is_ok());
        assert!(mgr.info(b).is_err());
    }
}
