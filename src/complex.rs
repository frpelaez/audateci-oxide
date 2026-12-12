use std::{
    fmt::{self, Display},
    ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign},
    str::FromStr,
};

#[allow(non_camel_case_types)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
/// A complex number with real and imaginary parts being f64
pub struct c128 {
    pub re: f64,
    pub im: f64,
}

impl c128 {
    pub const ZERO: Self = Self::new(0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 0.0);

    pub const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn from_polar(radius: f64, phase: f64) -> Self {
        let (sin, cos) = phase.sin_cos();
        Self::new(radius * cos, radius * sin)
    }

    pub const fn conj(self) -> Self {
        Self::new(self.re, -self.im)
    }

    pub fn norm_sqr(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn rad_arg(self) -> (f64, f64) {
        (self.abs(), self.arg())
    }

    pub fn exp(self) -> Self {
        let (sin, cos) = self.im.sin_cos();
        let mag = self.re.exp();
        Self::new(cos, sin) * mag
    }
}

impl From<f64> for c128 {
    fn from(re: f64) -> Self {
        Self::new(re, 0.0)
    }
}

impl From<(f64, f64)> for c128 {
    fn from(value: (f64, f64)) -> Self {
        Self {
            re: value.0,
            im: value.1,
        }
    }
}

impl From<[f64; 2]> for c128 {
    fn from(value: [f64; 2]) -> Self {
        Self {
            re: value[0],
            im: value[1],
        }
    }
}

impl Add<c128> for c128 {
    type Output = Self;

    fn add(self, rhs: c128) -> Self::Output {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }
}

impl AddAssign for c128 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub<c128> for c128 {
    type Output = Self;

    fn sub(self, rhs: c128) -> Self::Output {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }
}

impl SubAssign for c128 {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl Neg for c128 {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self::new(-self.re, -self.im)
    }
}

impl Mul<f64> for c128 {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Self {
            re: self.re * rhs,
            im: self.im * rhs,
        }
    }
}

impl Mul<c128> for c128 {
    type Output = Self;

    fn mul(self, rhs: c128) -> Self::Output {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }
}

impl Mul<c128> for f64 {
    type Output = c128;

    fn mul(self, rhs: c128) -> Self::Output {
        rhs * self
    }
}

impl MulAssign for c128 {
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

impl MulAssign<f64> for c128 {
    fn mul_assign(&mut self, rhs: f64) {
        *self = *self * rhs;
    }
}

impl Display for c128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.im.is_sign_negative() { "-" } else { "+" };
        write!(f, "{}{}{}i", self.re, sign, self.im.abs())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseComplexError {
    BadRealPart,
    BadImaginaryPart,
    MissingSignSeparator,
    MissingILiteral,
}

impl Display for ParseComplexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self {
            Self::BadRealPart => "invalid real part",
            Self::BadImaginaryPart => "invalid imaginary part",
            Self::MissingSignSeparator => "missing + or - between real and imaginary parts",
            Self::MissingILiteral => "missing trailing i",
        };
        f.write_str(reason)
    }
}

impl std::error::Error for ParseComplexError {}

impl FromStr for c128 {
    type Err = ParseComplexError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let body = s
            .strip_suffix('i')
            .ok_or(ParseComplexError::MissingILiteral)?;
        let separator = body
            .char_indices()
            .skip(1)
            .find(|&(index, ch)| {
                (ch == '+' || ch == '-') && !matches!(body.as_bytes()[index - 1], b'e' | b'E')
            })
            .ok_or(ParseComplexError::MissingSignSeparator)?;

        let (real, signed_imaginary) = body.split_at(separator.0);
        let imaginary = &signed_imaginary[1..];
        if imaginary.starts_with(['+', '-']) {
            return Err(ParseComplexError::BadImaginaryPart);
        }
        let re = real.parse().map_err(|_| ParseComplexError::BadRealPart)?;
        let magnitude: f64 = imaginary
            .parse()
            .map_err(|_| ParseComplexError::BadImaginaryPart)?;
        let im = if separator.1 == '-' {
            -magnitude
        } else {
            magnitude
        };
        Ok(Self::new(re, im))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_matches_complex_algebra() {
        let a = c128::new(1.0, 2.0);
        let b = c128::new(3.0, -4.0);
        assert_eq!(a + b, c128::new(4.0, -2.0));
        assert_eq!(a - b, c128::new(-2.0, 6.0));
        assert_eq!(a * b, c128::new(11.0, 2.0));
        assert_eq!(a * 2.0, c128::new(2.0, 4.0));
        assert_eq!(-a, c128::new(-1.0, -2.0));

        let mut value = a;
        value += b;
        value -= b;
        value *= b;
        value *= 0.5;
        assert_eq!(value, c128::new(5.5, 1.0));
    }

    #[test]
    fn conjugate_and_magnitude() {
        let value = c128::new(3.0, 4.0);
        assert_eq!(value.conj(), c128::new(3.0, -4.0));
        assert_eq!(value.norm_sqr(), 25.0);
        assert_eq!(value.abs(), 5.0);
        assert_eq!(c128::default(), c128::ZERO);
        assert_eq!(c128::from(1.0), c128::ONE);

        let quarter_turn = c128::from_polar(2.0, std::f64::consts::FRAC_PI_2);
        assert!(quarter_turn.re.abs() < 1e-14);
        assert!((quarter_turn.im - 2.0).abs() < 1e-14);
    }

    #[test]
    fn display_round_trips_signed_values_and_exponents() {
        for value in [
            c128::new(1.0, 2.0),
            c128::new(-1.0, -2.0),
            c128::new(-0.0, -0.0),
            c128::new(1e-12, -2e-12),
        ] {
            let parsed: c128 = value.to_string().parse().unwrap();
            assert_eq!(parsed.re.to_bits(), value.re.to_bits());
            assert_eq!(parsed.im.to_bits(), value.im.to_bits());
        }
        assert_eq!("1e-3+2e-4i".parse::<c128>().unwrap(), c128::new(1e-3, 2e-4));
    }

    #[test]
    fn parsing_reports_the_invalid_part() {
        assert_eq!(
            "1+2".parse::<c128>(),
            Err(ParseComplexError::MissingILiteral)
        );
        assert_eq!(
            "1i".parse::<c128>(),
            Err(ParseComplexError::MissingSignSeparator)
        );
        assert_eq!("x+2i".parse::<c128>(), Err(ParseComplexError::BadRealPart));
        assert_eq!(
            "1+xi".parse::<c128>(),
            Err(ParseComplexError::BadImaginaryPart)
        );
        assert_eq!(
            "1+-2i".parse::<c128>(),
            Err(ParseComplexError::BadImaginaryPart)
        );
    }
}
