//! 六参数行向量矩阵内核（几何表示的统一契约）。
//!
//! 行向量约定：P = [1, x, y]，M =
//!   1   Dx  Dy
//!   0   Xx  Xy
//!   0   Yx  Yy
//! P*M = (1, Dx + x*Xx + y*Yx, Dy + x*Xy + y*Yy)
//!
//! 六槽位 X=Dx, Y=Dy, Xx, Xy, Yx, Yy；方向由 (Xx, Xy) 决定。
//! 运行时值用 f64，已知的 0/1/-1 用 Const<N>（零大小类型）。
//!
//! 与 Entity 枚举互转：Entity 仍是 serde / DXF 的 wire 格式，
//! 本模块提供几何内核与别名，供后续把 Entity 枚举替换为矩阵表示。

use super::num::{Const, Num, One, Zero};
use super::Entity;
use crate::angle::Angle;

/// 六参数行向量变换矩阵。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shap<X, Y, Xx, Xy, Yx, Yy>(
    pub X,
    pub Y,
    pub Xx,
    pub Xy,
    pub Yx,
    pub Yy,
);

impl<X, Y, Xx, Xy, Yx, Yy> Shap<X, Y, Xx, Xy, Yx, Yy>
where
    X: Num, Y: Num, Xx: Num, Xy: Num, Yx: Num, Yy: Num,
{
    pub fn new(x: X, y: Y, xx: Xx, xy: Xy, yx: Yx, yy: Yy) -> Self {
        Shap(x, y, xx, xy, yx, yy)
    }

    /// P*M：把局部点 (px, py) 变换到世界坐标
    #[inline]
    pub fn apply(&self, px: f64, py: f64) -> (f64, f64) {
        let dx = self.0.value();
        let dy = self.1.value();
        let xx = self.2.value();
        let xy = self.3.value();
        let yx = self.4.value();
        let yy = self.5.value();
        (dx + px * xx + py * yx, dy + px * xy + py * yy)
    }

    /// 取六参数数组（组合运算用）
    pub fn array(&self) -> [f64; 6] {
        [
            self.0.value(), self.1.value(),
            self.2.value(), self.3.value(),
            self.4.value(), self.5.value(),
        ]
    }
}

/// 全 f64 的矩阵（组合结果、运行时通用表示）
pub type ShapF = Shap<f64, f64, f64, f64, f64, f64>;

impl ShapF {
    pub fn from_array(a: [f64; 6]) -> Self {
        Shap(a[0], a[1], a[2], a[3], a[4], a[5])
    }
}

/// 单位矩阵：(0, 0, 1, 0, 0, 1)
pub type Identity = Shap<Zero, Zero, One, Zero, Zero, One>;

pub fn identity() -> Identity {
    Shap(Const, Const, Const, Const, Const, Const)
}

/// M1 * M2（行向量约定，先 M1 后 M2）
pub fn compose<M1, M2>(m1: &M1, m2: &M2) -> ShapF
where
    M1: Matrix6,
    M2: Matrix6,
{
    let a = m1.array();
    let b = m2.array();
    let (dx1, dy1, xx1, xy1, yx1, yy1) = (a[0], a[1], a[2], a[3], a[4], a[5]);
    let (dx2, dy2, xx2, xy2, yx2, yy2) = (b[0], b[1], b[2], b[3], b[4], b[5]);
    ShapF::from_array([
        dx2 + dx1 * xx2 + dy1 * yx2,
        dy2 + dx1 * xy2 + dy1 * yy2,
        xx1 * xx2 + xy1 * yx2,
        xx1 * xy2 + xy1 * yy2,
        yx1 * xx2 + yy1 * yx2,
        yx1 * xy2 + yy1 * yy2,
    ])
}

/// 统一取六参数（ trait 形式，供 compose 泛型使用）
pub trait Matrix6 {
    fn array(&self) -> [f64; 6];
}

impl<X, Y, Xx, Xy, Yx, Yy> Matrix6 for Shap<X, Y, Xx, Xy, Yx, Yy>
where
    X: Num, Y: Num, Xx: Num, Xy: Num, Yx: Num, Yy: Num,
{
    fn array(&self) -> [f64; 6] { Shap::array(self) }
}

// ---- 元素别名（line 等保留为别名）----

/// 点：(x, y, 0, 0, 0, 0)
pub type Point = Shap<f64, f64, Zero, Zero, Zero, Zero>;

/// 线段：起点 (x1,y1)，方向 (dx,dy)=(Xx,Xy)
pub type Line = Shap<f64, f64, f64, f64, Zero, Zero>;

/// 圆：圆心 (Ox,Oy)，半径 r，线性部分 diag(r,r)
pub type Circle = Shap<f64, f64, f64, Zero, Zero, f64>;

/// 椭圆：中心 (Ox,Oy)，长半轴 Ra，短半轴 Rb（与圆同类型，靠 kind 区分语义）
pub type Ellipse = Shap<f64, f64, f64, Zero, Zero, f64>;

/// 图块插入：插入点 + 缩放 + 旋转，六参数全运行时
pub type BlockRef = Shap<f64, f64, f64, f64, f64, f64>;

// ---- 元素构造函数 ----

pub fn point(x: f64, y: f64) -> Point { Shap(x, y, Const, Const, Const, Const) }

pub fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Line {
    Shap(x1, y1, x2 - x1, y2 - y1, Const, Const)
}

pub fn circle(cx: f64, cy: f64, r: f64) -> Circle {
    Shap(cx, cy, r, Const, Const, r)
}

pub fn block_ref(x: f64, y: f64, sx: f64, sy: f64, a: Angle) -> BlockRef {
    let c = a.unit_x();
    let s = a.unit_y();
    Shap(x, y, sx * c, sy * s, -sx * s, sy * c)
}

// ---- 基础变换矩阵 ----

pub fn translation(dx: f64, dy: f64) -> Shap<f64, f64, One, Zero, Zero, One> {
    Shap(dx, dy, Const, Const, Const, Const)
}

pub fn scale(sx: f64, sy: f64) -> Shap<Zero, Zero, f64, Zero, Zero, f64> {
    Shap(Const, Const, sx, Const, Const, sy)
}

/// 旋转矩阵：(0, 0, cos, sin, -sin, cos)
pub fn rotation(a: Angle) -> Shap<Zero, Zero, f64, f64, f64, f64> {
    let c = a.unit_x();
    let s = a.unit_y();
    Shap(Const, Const, c, s, -s, c)
}

// ---- Entity ↔ 矩阵互转 ----

/// Entity 转全 f64 矩阵（不改变 wire 格式，供几何计算用）
pub fn shap_from_entity(e: &Entity) -> ShapF {
    match e {
        Entity::Point { x, y } => Shap(*x, *y, 0.0, 0.0, 0.0, 0.0),
        Entity::Line { x1, y1, x2, y2 } => Shap(*x1, *y1, x2 - x1, y2 - y1, 0.0, 0.0),
        Entity::Circle { cx, cy, r } => Shap(*cx, *cy, *r, 0.0, 0.0, *r),
        Entity::Arc { cx, cy, r, .. } => Shap(*cx, *cy, *r, 0.0, 0.0, *r),
    }
}

/// 矩阵转 Entity（仅能转回四类基本元素，圆弧角度另传度数）
pub fn entity_from_shap(m: &ShapF, kind: super::EntityType, start: f64, end: f64) -> Entity {
    let a = m.array();
    match kind {
        super::EntityType::Point => Entity::Point { x: a[0], y: a[1] },
        super::EntityType::Line => Entity::Line {
            x1: a[0], y1: a[1], x2: a[0] + a[2], y2: a[1] + a[3],
        },
        super::EntityType::Circle => Entity::Circle { cx: a[0], cy: a[1], r: a[2] },
        super::EntityType::Arc => Entity::Arc {
            cx: a[0], cy: a[1], r: a[2], start, end,
        },
        _ => Entity::Point { x: a[0], y: a[1] },
    }
}

// ---- 常量重导出，便于使用 ----
pub use super::num::{Const as MatrixConst, NegOne as MatrixNegOne, One as MatrixOne, Zero as MatrixZero};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::angle::{approx, ANGLE90};

    #[test]
    fn aliases_are_right_types() {
        let p = point(3.0, 4.0);
        assert_eq!(p.apply(0.0, 0.0), (3.0, 4.0));
        assert_eq!(std::mem::size_of::<Point>(), 16);

        let l = line(1.0, 2.0, 4.0, 6.0);
        assert_eq!(l.apply(0.0, 0.0), (1.0, 2.0));
        assert_eq!(l.apply(1.0, 0.0), (4.0, 6.0));
        assert_eq!(std::mem::size_of::<Line>(), 32);

        let c = circle(10.0, 20.0, 5.0);
        assert_eq!(c.apply(1.0, 0.0), (15.0, 20.0));
        assert_eq!(std::mem::size_of::<Circle>(), 32);
    }

    #[test]
    fn identity_and_compose() {
        let m = identity();
        assert_eq!(m.apply(3.0, 4.0), (3.0, 4.0));
        assert_eq!(std::mem::size_of_val(&m), 0);

        let t = translation(10.0, 20.0);
        let r = rotation(ANGLE90);
        let c = compose(&t, &r);
        // 行向量 P*T*R = 先平移(10,20)再转90°：(1,0)->(11,20)->(-20,11)
        let (x, y) = c.apply(1.0, 0.0);
        assert!(approx(x, -20.0));
        assert!(approx(y, 11.0));
    }

    #[test]
    fn entity_roundtrip() {
        let e = Entity::Line { x1: 1.0, y1: 2.0, x2: 4.0, y2: 6.0 };
        let m = shap_from_entity(&e);
        let back = entity_from_shap(&m, super::super::EntityType::Line, 0.0, 0.0);
        assert_eq!(back, e);

        let e = Entity::Circle { cx: 3.0, cy: 4.0, r: 5.0 };
        let m = shap_from_entity(&e);
        let back = entity_from_shap(&m, super::super::EntityType::Circle, 0.0, 0.0);
        assert_eq!(back, e);
    }
}
