//! 对象模型层（VB / ActiveX 风格句柄）。
//!
//! 以公开的对象层次 `Application → Documents → Document → ModelSpace → Entity`
//! 建模：**对象是唯一真源**，对象自带方法（新建 / 修改 / 删除 / 查询）。
//! 命令、HTTP、GUI、shell 都只是“在某个对象上调用某个方法”的不同编码。
//!
//! ## 句柄链式与 Rust 借用
//!
//! VB 是 COM 引用模型，可直接 `doc.Save()`。Rust 里对象存在 `DocumentManager`
//! 的 `Vec` 中，方法需要 `&mut self`。这里用**句柄（handle）**解决：
//! - 每个句柄持有 `&'a mut DocumentManager`；
//! - **导航方法消费 self**（`documents()` / `add()` / `modelspace()` / `item()`），
//!   把同一个可变借用传给子对象，从而支持链式调用；
//! - **动作方法取 `&mut self`**（`save()` / `add_line()` / `delete()`），
//!   因为动作后对象仍可继续使用。
//!
//! 于是可以写出贴近 VB 的代码：
//! ```ignore
//! Application::new(&mut mgr)
//!     .documents().add()
//!     .modelspace().add_line(0.0, 0.0, 10.0, 10.0)?;
//! ```
//!
//! 合规边界：只借鉴公开对象模型的**功能分层与命名**，结构体、方法签名与实现
//! 全部自行设计，不接触任何受版权保护的表达，符合 Clean Room / MIT 路线。

use std::path::Path;

use a11_id::Id;

use crate::document::{DocumentInfo, DocumentManager};
use crate::entity::Entity;

/// 应用根对象，对应 `Application`。
pub struct Application<'a> {
    mgr: &'a mut DocumentManager,
}

impl<'a> Application<'a> {
    /// 用文档管理器构造应用根对象。
    pub fn new(mgr: &'a mut DocumentManager) -> Self {
        Self { mgr }
    }

    /// `Application.Documents` —— 进入图纸集合。
    pub fn documents(self) -> Documents<'a> {
        Documents { mgr: self.mgr }
    }

    /// `Application.ActiveDocument` —— 当前活动图纸的句柄；无活动图纸返回 `None`。
    pub fn active_document(self) -> Option<DocumentRef<'a>> {
        let id = self.mgr.active_id()?;
        Some(DocumentRef { mgr: self.mgr, id })
    }

    /// 活动图纸摘要（只读）。
    pub fn active_info(&self) -> Option<DocumentInfo> {
        self.mgr.active_info()
    }
}

/// 图纸集合，对应 `Documents`。
pub struct Documents<'a> {
    mgr: &'a mut DocumentManager,
}

impl<'a> Documents<'a> {
    /// `Documents.Add` —— 新建图纸并返回其句柄。
    pub fn add(self) -> DocumentRef<'a> {
        let id = self.mgr.new_document();
        DocumentRef { mgr: self.mgr, id }
    }

    /// `Documents.Open` —— 打开 DXF 并返回其句柄。
    pub fn open(self, path: impl AsRef<Path>) -> Result<DocumentRef<'a>, String> {
        let id = self.mgr.open_document(path)?;
        Ok(DocumentRef { mgr: self.mgr, id })
    }

    /// `Documents.Item(id)` —— 按 id 取图纸句柄；不存在返回 `None`。
    pub fn item(self, id: Id) -> Option<DocumentRef<'a>> {
        if self.mgr.info(id).is_err() {
            return None;
        }
        Some(DocumentRef { mgr: self.mgr, id })
    }

    /// `Documents.Count`。
    pub fn count(&self) -> usize {
        self.mgr.infos().len()
    }

    /// 所有图纸摘要。
    pub fn infos(&self) -> Vec<DocumentInfo> {
        self.mgr.infos()
    }

    /// 保存所有脏图纸（对应遍历 `Documents` 逐个 `Save`）。
    pub fn save_all(&mut self) -> Result<Vec<String>, String> {
        self.mgr.save_all()
    }
}

/// 单张图纸，对应 `Document`。
pub struct DocumentRef<'a> {
    mgr: &'a mut DocumentManager,
    id: Id,
}

impl<'a> DocumentRef<'a> {
    /// 该图纸的稳定 id。
    pub fn id(&self) -> Id {
        self.id
    }

    /// 图纸摘要。
    pub fn info(&self) -> Result<DocumentInfo, String> {
        self.mgr.info(self.id)
    }

    /// `Document.Save` —— 写回已有路径。
    pub fn save(&mut self) -> Result<(), String> {
        self.mgr.save(self.id)
    }

    /// `Document.SaveAs` —— 另存到指定路径。
    pub fn save_as(&mut self, path: impl AsRef<Path>) -> Result<(), String> {
        self.mgr.save_as(self.id, path)
    }

    /// `Document.Close` —— 关闭图纸。
    pub fn close(&mut self) -> Result<(), String> {
        self.mgr.close(self.id)
    }

    /// `Document.Activate` —— 设为活动图纸。
    pub fn activate(&mut self) -> Result<(), String> {
        self.mgr.set_active(self.id)
    }

    /// `Document.ModelSpace` —— 进入模型空间集合。
    pub fn modelspace(self) -> ModelSpaceRef<'a> {
        ModelSpaceRef { mgr: self.mgr, doc: self.id }
    }
}

/// 模型空间集合，对应 `ModelSpace`。
pub struct ModelSpaceRef<'a> {
    mgr: &'a mut DocumentManager,
    doc: Id,
}

impl<'a> ModelSpaceRef<'a> {
    /// `ModelSpace.AddPoint`。
    pub fn add_point(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.mgr.add_entity(self.doc, Entity::Point { x, y })
    }

    /// `ModelSpace.AddLine`。
    pub fn add_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
        self.mgr.add_entity(self.doc, Entity::Line { x1, y1, x2, y2 })
    }

    /// `ModelSpace.AddCircle`。
    pub fn add_circle(&mut self, cx: f64, cy: f64, r: f64) -> Result<(), String> {
        self.mgr.add_entity(self.doc, Entity::Circle { cx, cy, r })
    }

    /// `ModelSpace.AddArc`（角度单位为度，对应 DXF 组码 50/51）。
    pub fn add_arc(
        &mut self,
        cx: f64,
        cy: f64,
        r: f64,
        start: f64,
        end: f64,
    ) -> Result<(), String> {
        self.mgr.add_entity(self.doc, Entity::Arc { cx, cy, r, start, end })
    }

    /// 添加任意图元（供 HTTP/GUI 提交结构化图元时使用）。
    pub fn add_entity(&mut self, entity: Entity) -> Result<(), String> {
        self.mgr.add_entity(self.doc, entity)
    }

    /// `ModelSpace.Item(index)` —— 取图元句柄；越界返回 `None`。
    pub fn item(&mut self, index: usize) -> Option<EntityRef<'_>> {
        if self.mgr.entity_at(self.doc, index).is_err() {
            return None;
        }
        Some(EntityRef { mgr: &mut *self.mgr, doc: self.doc, index })
    }

    /// 全部图元。
    pub fn entities(&self) -> Result<Vec<Entity>, String> {
        self.mgr.entities(self.doc)
    }

    /// `ModelSpace.Count`。
    pub fn count(&self) -> Result<usize, String> {
        Ok(self.entities()?.len())
    }
}

/// 单个图元，对应 `Entity`。
pub struct EntityRef<'a> {
    mgr: &'a mut DocumentManager,
    doc: Id,
    index: usize,
}

impl<'a> EntityRef<'a> {
    /// 读取当前图元数据。
    pub fn get(&self) -> Result<Entity, String> {
        self.mgr.entity_at(self.doc, self.index)
    }

    /// `Entity.Modify` —— 整体替换该图元的数据。
    pub fn modify(&mut self, entity: Entity) -> Result<(), String> {
        self.mgr.replace_entity(self.doc, self.index, entity)
    }

    /// `Entity.Delete` —— 删除该图元。
    pub fn delete(&mut self) -> Result<(), String> {
        self.mgr.delete_entity(self.doc, self.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vb_style_chain() {
        let mut mgr = DocumentManager::new();
        {
            let mut ms = Application::new(&mut mgr)
                .documents()
                .add()
                .modelspace();
            ms.add_line(0.0, 0.0, 10.0, 10.0).unwrap();
            ms.add_circle(5.0, 5.0, 2.0).unwrap();
            assert_eq!(ms.count().unwrap(), 2);
        }
        assert_eq!(mgr.active_info().unwrap().entity_count, 2);
    }

    #[test]
    fn entity_modify_and_delete() {
        let mut mgr = DocumentManager::new();
        {
            let mut ms = Application::new(&mut mgr)
                .documents()
                .add()
                .modelspace();
            ms.add_line(0.0, 0.0, 1.0, 1.0).unwrap();
            let mut ent = ms.item(0).unwrap();
            assert!(matches!(ent.get().unwrap(), Entity::Line { .. }));
            ent.modify(Entity::Point { x: 3.0, y: 4.0 }).unwrap();
            assert!(matches!(ent.get().unwrap(), Entity::Point { .. }));
            ent.delete().unwrap();
        }
        assert_eq!(mgr.active_info().unwrap().entity_count, 0);
    }

    #[test]
    fn document_methods() {
        let mut mgr = DocumentManager::new();
        let mut doc = Application::new(&mut mgr).documents().add();
        let id = doc.id();
        doc.activate().unwrap();
        // save 未保存过会报错，符合对象方法语义。
        assert!(doc.save().is_err());
        assert_eq!(doc.info().unwrap().id, id);
        doc.close().unwrap();
    }

    #[test]
    fn documents_collection() {
        let mut mgr = DocumentManager::new();
        {
            let docs = Application::new(&mut mgr).documents();
            assert_eq!(docs.count(), 0);
            // 导航方法消费 self：add() 把借用转给 DocumentRef，docs 不能再复用。
            let d = docs.add();
            assert_eq!(d.info().unwrap().name, "未命名-1");
        }
    }
}
