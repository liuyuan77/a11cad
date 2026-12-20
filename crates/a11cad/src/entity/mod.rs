//! 2D 几何实体模块。
//!
//! 目标：定义点、线、圆、圆弧、椭圆、样条、多段线等实体，
//! 以及图层、块、标注等图纸语义。
//!
//! 当前实现最小 DXF R12 子集所需的四种图元：点、线、圆、圆弧。
//! 数据结构按公开 DXF 规范独立定义，不接触任何 GPL 源码。

use serde::{Deserialize, Serialize};

pub mod num;
pub mod shap;

pub use num::{Const, NegOne, Num, One, Zero};
pub use shap::{
    block_ref, circle, compose, entity_from_shap, identity, line, point, rotation, scale,
    shap_from_entity, translation, BlockRef, Circle, Ellipse, Identity, Line, Matrix6, Point,
    Shap, ShapF,
};

/// 实体类型（按公开 DXF 规范定义，独立实现）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityType {
    Point,
    Line,
    Arc,
    Circle,
    Ellipse,
    Polyline,
    Spline,
    Text,
    Hatch,
    Dimension,
}

/// 带坐标数据的图元（最小可保存/加载集）。
///
/// JSON 表示使用内部标记 `type`，例如：
/// `{"type":"Line","x1":0.0,"y1":0.0,"x2":10.0,"y2":10.0}`。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Entity {
    Point { x: f64, y: f64 },
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Arc { cx: f64, cy: f64, r: f64, start: f64, end: f64 },
}

impl Entity {
    /// 返回该图元的实体类型标签。
    pub fn kind(&self) -> EntityType {
        match self {
            Entity::Point { .. } => EntityType::Point,
            Entity::Line { .. } => EntityType::Line,
            Entity::Circle { .. } => EntityType::Circle,
            Entity::Arc { .. } => EntityType::Arc,
        }
    }
}

// TODO: 椭圆、样条、多段线、文字、填充、标注，以及图层与块。
