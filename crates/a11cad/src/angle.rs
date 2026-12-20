//! 角度类（弧度制），行向量旋转矩阵用。
//! 修正旧版：degree() 命名、浮点近似比较、rad 归一化。

use std::ops::{Add, Div, Mul, Sub};

const PI: f64 = std::f64::consts::PI;
const RADIAN2DEGREE: f64 = 180.0 / PI;

pub const ANGLE0: Angle = Angle { rad: 0.0 };
pub const ANGLE30: Angle = Angle { rad: PI / 6.0 };
pub const ANGLE45: Angle = Angle { rad: PI / 4.0 };
pub const ANGLE60: Angle = Angle { rad: PI / 3.0 };
pub const ANGLE90: Angle = Angle { rad: PI / 2.0 };
pub const ANGLE180: Angle = Angle { rad: PI };

#[derive(Debug, Clone, Copy)]
pub struct Angle {
    pub rad: f64,
}

impl PartialEq for Angle {
    fn eq(&self, other: &Self) -> bool {
        approx(self.rad, other.rad)
    }
}

impl Angle {
    pub fn new(rad: f64) -> Angle { Angle { rad } }
    pub fn from_radian(rad: f64) -> Angle { Angle { rad } }

    /// 由方向向量 (x, y) 求角度
    pub fn from(x: f64, y: f64) -> Angle { Angle { rad: y.atan2(x) } }

    pub fn radian(&self) -> f64 { self.rad }
    pub fn degree(&self) -> f64 { self.rad * RADIAN2DEGREE }
    pub fn set_degree(&mut self, degree: f64) { self.rad = degree / RADIAN2DEGREE; }
    pub fn set_radian(&mut self, rad: f64) { self.rad = rad; }

    pub fn unit_x(&self) -> f64 { self.rad.cos() }
    pub fn unit_y(&self) -> f64 { self.rad.sin() }
    pub fn gradient(&self) -> f64 { self.rad.tan() }
    pub fn abs(&self) -> Angle { Angle { rad: self.rad.abs() } }

    /// 归一化到 (-PI, PI]
    pub fn normalize(&self) -> Angle {
        let two_pi = 2.0 * PI;
        let mut r = self.rad % two_pi;
        if r <= -PI { r += two_pi; }
        if r > PI { r -= two_pi; }
        Angle { rad: r }
    }
}

/// 浮点近似相等
pub fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

impl Add<Angle> for Angle {
    type Output = Self;
    fn add(self, other: Self) -> Angle { Angle::new(self.rad + other.rad) }
}

impl Sub<Angle> for Angle {
    type Output = Self;
    fn sub(self, other: Self) -> Angle { Angle::new(self.rad - other.rad) }
}

impl Mul<f64> for Angle {
    type Output = Self;
    fn mul(self, scale: f64) -> Angle { Angle::new(self.rad * scale) }
}

impl Div<f64> for Angle {
    type Output = Self;
    fn div(self, scale: f64) -> Angle { Angle::new(self.rad / scale) }
}

/// Angle * Angle == 角度相加（与旋转矩阵连乘语义一致）
impl Mul<Angle> for Angle {
    type Output = Self;
    fn mul(self, other: Self) -> Angle { Angle::new(self.rad + other.rad) }
}

/// Angle / Angle == 角度相减
impl Div<Angle> for Angle {
    type Output = Self;
    fn div(self, other: Self) -> Angle { Angle::new(self.rad - other.rad) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants() {
        assert_eq!(ANGLE0.rad, 0.0);
        assert_eq!(Angle::new(0.0), ANGLE0);
        assert_eq!(Angle::from(1.0, 1.0), ANGLE45);
        assert_eq!(Angle::new(PI / 2.0), ANGLE90);
        assert_eq!(Angle::new(PI), ANGLE180);
    }

    #[test]
    fn degree_roundtrip() {
        let mut a = ANGLE0;
        a.set_degree(90.0);
        assert!(approx(a.radian(), PI / 2.0));
        assert!(approx(a.degree(), 90.0));
    }

    #[test]
    fn unit_vector() {
        let a = Angle::from(1.0, 1.0);
        assert!(approx(a.unit_y() / a.unit_x(), 1.0));
    }

    #[test]
    fn operators() {
        assert_eq!(ANGLE45 + ANGLE45, ANGLE180 - ANGLE90);
        assert_eq!(ANGLE45 * 2.0, ANGLE180 / 2.0);
        assert_eq!(ANGLE45 * ANGLE45, ANGLE180 / ANGLE90);
    }

    #[test]
    fn normalize_range() {
        let a = Angle::new(3.0 * PI);
        let n = a.normalize();
        assert!(n.rad > -PI && n.rad <= PI);
        assert!(approx(n.rad, PI));
    }
}
