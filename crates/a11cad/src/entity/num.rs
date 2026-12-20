//! 数值层：f64 运行时值 + Const<N> 编译期常量（零大小类型）。
//!
//! 供六参数矩阵使用：坐标等运行时值用 f64，已知的 0 / 1 / -1 用 Const<N>，
//! 通过 Num trait 统一取值，使二者可混用在矩阵的六个槽位。

/// 编译期整数常量，零大小类型。
/// Const<0> = Zero, Const<1> = One, Const<-1> = NegOne
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Const<const N: i64>;

/// 常用常量别名
pub type Zero = Const<0>;
pub type One = Const<1>;
pub type NegOne = Const<-1>;

/// 可参与矩阵运算的数值类型
pub trait Num: Copy {
    /// 取 f64 值
    fn value(self) -> f64;
    /// 是否编译期已知为 0
    fn is_zero() -> bool { false }
    /// 是否编译期已知为 1
    fn is_one() -> bool { false }
}

impl Num for f64 {
    #[inline]
    fn value(self) -> f64 { self }
}

impl<const N: i64> Num for Const<N> {
    #[inline]
    fn value(self) -> f64 { N as f64 }

    #[inline]
    fn is_zero() -> bool { N == 0 }

    #[inline]
    fn is_one() -> bool { N == 1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn const_is_zero_sized() {
        assert_eq!(std::mem::size_of::<Const<0>>(), 0);
        assert_eq!(std::mem::size_of::<f64>(), 8);
    }

    #[test]
    fn const_value() {
        assert_eq!(Const::<0>.value(), 0.0);
        assert_eq!(Const::<1>.value(), 1.0);
        assert_eq!(Const::<-1>.value(), -1.0);
    }

    #[test]
    fn flags() {
        assert!(Const::<0>::is_zero());
        assert!(Const::<1>::is_one());
        assert!(!f64::is_zero());
        assert!(!f64::is_one());
    }
}
