//! Framework for rational numbers (aka fractions).

use syn::{BinOp, Expr, Lit, UnOp, spanned::Spanned};

/// Models a rational number.
/// 
/// Construction enforces a reduced fraction and a positive denominator (i.e., negative signs in the denominator are automatically moved to the numerator).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rational {
    pub num: i128,
    pub den: i128,
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Rational {
    pub const ZERO: Rational = Rational { num: 0, den: 1 };
    pub const ONE: Rational = Rational { num: 1, den: 1 };

    pub fn new(num: i128, den: i128) -> Option<Rational> {
        if den == 0 {
            return None;
        }
        let g = gcd(num, den);
        let sign = den.signum();
        Some(Rational {
            num: sign * num / g,
            den: sign * den / g,
        })
    }

    pub fn pow10(exp: i32) -> Option<Rational> {
        let p = 10_i128.checked_pow(exp.unsigned_abs())?;
        if exp < 0 {
            Rational::new(1, p)
        } else {
            Rational::new(p, 1)
        }
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    pub fn neg(self) -> Option<Rational> {
        Rational::new(self.num.checked_neg()?, self.den)
    }

    pub fn add(self, rhs: Rational) -> Option<Rational> {
        let num = self.num.checked_mul(rhs.den)?.checked_add(rhs.num.checked_mul(self.den)?)?;
        Rational::new(num, self.den.checked_mul(rhs.den)?)
    }

    pub fn sub(self, rhs: Rational) -> Option<Rational> {
        self.add(rhs.neg()?)
    }

    pub fn mul(self, rhs: Rational) -> Option<Rational> {
        // Cross-reduce first because we want intermediates to stay small
        let (g1, g2) = (gcd(self.num, rhs.den).max(1), gcd(rhs.num, self.den).max(1));
        Rational::new(
            (self.num / g1).checked_mul(rhs.num / g2)?,
            (self.den / g2).checked_mul(rhs.den / g1)?,
        )
    }

    pub fn div(self, rhs: Rational) -> Option<Rational> {
        self.mul(Rational::new(rhs.den, rhs.num)?)
    }

    /// Checks if the fraction is an exact power of ten. If so, it returns `Some(exponent)`. If not, it returns `None`.
    pub fn pow10_exponent(self) -> Option<i32> {
        let (big, negative) = match (self.num, self.den) {
            (n, 1) => (n, false),
            (1, d) => (d, true),
            _ => return None,
        };
        let mut e = 0;
        let mut v = big;
        while v > 1 && v % 10 == 0 {
            v /= 10;
            e += 1;
        }
        (v == 1).then_some(if negative { -e } else { e })
    }

    /// Returns a human-readable value of the rational for doc purposes.
    /// Very large/small values use scientific notation.
    /// Examples: `10⁻³`, `0.3048`, `3600`, `3.6⋅10¹⁸` or `5/18`.
    pub fn describe(self) -> String {
        if let Some(e) = self.pow10_exponent() {
            return if e == 0 {
                "1".into()
            } else {
                format!("10{}", superscript(e))
            };
        }
        // A fraction terminates as a decimal (aka. has a finite number of digits) iff its denominator is 2^a * 5^b.
        let (mut d, mut twos, mut fives) = (self.den, 0_u32, 0_u32);
        while d % 2 == 0 {
            d /= 2;
            twos += 1;
        }
        while d % 5 == 0 {
            d /= 5;
            fives += 1;
        }
        if d != 1 {
            return format!("{}/{}", self.num, self.den);
        }
        let places = twos.max(fives);
        let Some(scaled) = 10_i128.checked_pow(places).and_then(|p| self.num.checked_mul(p / self.den))
        else {
            return format!("{}/{}", self.num, self.den);
        };
        let digits = scaled.unsigned_abs().to_string();
        let sign = if scaled < 0 { "-" } else { "" };
        let places = places as usize;
        // Power of ten of the leading digit.
        let exp = digits.len() as i32 - 1 - places as i32;
        if !(-3..6).contains(&exp) {
            let (first, rest) = digits.trim_end_matches('0').split_at(1);
            let point = if rest.is_empty() { "" } else { "." };
            return format!("{sign}{first}{point}{rest}⋅10{}", superscript(exp));
        }
        if places == 0 {
            return format!("{sign}{digits}");
        }
        let digits = format!("{digits:0>width$}", width = places + 1);
        let (int, frac) = digits.split_at(digits.len() - places);
        format!("{sign}{int}.{}", frac.trim_end_matches('0'))
    }

    /// Converts this rational to the closest `f32` to this value.
    /// 
    /// This does manual long division with the integers. It doesn't just do `self.num as f32 / self.den as f32`, since
    /// that could do float rounding. Luckily since this is offline codegen, we can afford the cost of doing manual long
    /// division if it means we get a more accurate result.
    /// 
    /// Anyway, the long division works by incrementally doing long division with the integers and appending the result to a string,
    /// until we have a string out to 60 significant digits. Then, we use `str::parse()` to turn it into an `f32`. `str::parse()` rounds correctly
    /// according to the rust docs.
    pub fn to_f32(self) -> f32 {
        let (mut rem, mut den) = (self.num.unsigned_abs(), self.den.unsigned_abs());
        let int = rem / den;
        rem %= den;
        let mut text = format!("{}{int}.", if self.num < 0 { "-" } else { "" });
        let mut significant = if int == 0 { 0 } else { int.to_string().len() };
        let mut places = 0;
        while rem != 0 && significant < 60 && places < 200 {
            while rem.checked_mul(10).is_none() {
                (rem, den) = (rem / 2, den / 2);
            }
            rem *= 10;
            let digit = rem / den;
            rem %= den;
            text.push(char::from(b'0' + digit as u8));
            places += 1;
            if significant > 0 || digit != 0 {
                significant += 1;
            }
        }
        if text.ends_with('.') {
            text.push('0');
        }
        text.parse().expect("a decimal always parses as f32")
    }

    /// Attempts to convert this value to an exact `f32`. If an `f32` cannot represent this value exactly, this will return `None`.
    pub fn exact_f32(self) -> Option<f32> {
        let value = self.to_f32();
        (Rational::from_f32(value) == Some(self)).then_some(value)
    }

    /// Creates a Rational from an `f32`. If the `f32` is infinite, NaN, or too large/small for an `i128` fraction, this will return `None`.
    pub fn from_f32(value: f32) -> Option<Rational> {
        if !value.is_finite() {
            return None;
        }
        let bits = value.to_bits();
        let biased = ((bits >> 23) & 0xff) as i32;
        let fraction = i128::from(bits & 0x7f_ffff);
        let (mantissa, exp) = if biased == 0 {
            (fraction, -149)
        } else {
            (fraction | 0x80_0000, biased - 150)
        };
        if mantissa == 0 {
            return Some(Rational::ZERO);
        }
        
        // Need to drop trailing zero bits so powers of two near the edges will still fit.
        let shift = mantissa.trailing_zeros();
        let (mantissa, exp) = (mantissa >> shift, exp + shift as i32);
        let mantissa = if bits >> 31 == 1 { -mantissa } else { mantissa };
        let power = 2_i128.checked_pow(exp.unsigned_abs())?;
        if exp >= 0 {
            Rational::new(mantissa.checked_mul(power)?, 1)
        } else {
            Rational::new(mantissa, power)
        }
    }

    /// Creates a `Rational` from a decimal literal string (e.g., `0.3048`, `1e-4`, `3600`, etc).
    fn from_string(digits: &str) -> Option<Rational> {
        let (mantissa, exp) = match digits.find(['e', 'E']) {
            Some(i) => (&digits[..i], digits[i + 1..].parse::<i32>().ok()?),
            None => (digits, 0),
        };
        let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let n: i128 = format!("{int}{frac}").parse().ok()?;
        Rational::new(n, 1)?.mul(Rational::pow10(
            exp.checked_sub(i32::try_from(frac.len()).ok()?)?,
        )?)
    }
}

fn superscript(e: i32) -> String {
    e.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            _ => '⁹',
        })
        .collect()
}

/// Models an affine value.
/// 
/// In other words, models `f(unit) = a * unit + b`, where `unit` is some unit's value.
#[derive(Clone, Copy)]
pub struct Affine {
    pub a: Rational,
    pub b: Rational,
}
impl Affine {
    /// Creates an `Affine` from an `Expr`. Basically, takes a unit definition expression and works out its exact
    /// value as an `Affine`.
    pub fn from_expression(expr: &Expr) -> syn::Result<Affine> {
        let err = |msg: &str| syn::Error::new(expr.span(), msg);
        let overflow = || err("arithmetic overflow while evaluating this unit definition");
        let scale = |v: Affine, k: Rational| -> syn::Result<Affine> {
            Ok(Affine {
                a: v.a.mul(k).ok_or_else(overflow)?,
                b: v.b.mul(k).ok_or_else(overflow)?,
            })
        };
        match expr {
            Expr::Lit(lit) => {
                let digits = match &lit.lit {
                    Lit::Int(i) => i.base10_digits(),
                    Lit::Float(f) => f.base10_digits(),
                    _ => return Err(err("expected a number")),
                };
                Ok(Affine {
                    a: Rational::ZERO,
                    b: Rational::from_string(digits).ok_or_else(overflow)?,
                })
            }
            Expr::Path(p) if p.path.is_ident("x") => Ok(Affine {
                a: Rational::ONE,
                b: Rational::ZERO,
            }),
            Expr::Paren(p) => Affine::from_expression(&p.expr),
            Expr::Group(g) => Affine::from_expression(&g.expr),
            Expr::Unary(u) if matches!(u.op, UnOp::Neg(_)) => {
                scale(Affine::from_expression(&u.expr)?, Rational::new(-1, 1).ok_or_else(overflow)?)
            }
            Expr::Binary(bin) => {
                let (l, r) = (Affine::from_expression(&bin.left)?, Affine::from_expression(&bin.right)?);
                match bin.op {
                    BinOp::Add(_) => Ok(Affine {
                        a: l.a.add(r.a).ok_or_else(overflow)?,
                        b: l.b.add(r.b).ok_or_else(overflow)?,
                    }),
                    BinOp::Sub(_) => Ok(Affine {
                        a: l.a.sub(r.a).ok_or_else(overflow)?,
                        b: l.b.sub(r.b).ok_or_else(overflow)?,
                    }),
                    BinOp::Mul(_) if l.a.is_zero() => scale(r, l.b),
                    BinOp::Mul(_) if r.a.is_zero() => scale(l, r.b),
                    BinOp::Mul(_) => Err(err("a unit definition must be linear in `x`")),
                    BinOp::Div(_) if !r.a.is_zero() => {
                        Err(err("can't divide by an expression containing `x`"))
                    }
                    BinOp::Div(_) if r.b.is_zero() => Err(err("division by zero")),
                    BinOp::Div(_) => scale(l, Rational::new(r.b.den, r.b.num).ok_or_else(overflow)?),
                    _ => Err(err(
                        "only `+`, `-`, `*` and `/` are allowed in a unit definition",
                    )),
                }
            }
            _ => Err(err(
                "a unit definition may only use `x`, numbers, `+ - * /` and parentheses",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Rational;

    fn r(num: i128, den: i128) -> Rational {
        Rational::new(num, den).unwrap()
    }

    #[test]
    fn to_f32_is_correctly_rounded() {
        assert_eq!(r(5, 9).to_f32(), 5.0 / 9.0);
        assert_eq!(r(1, 1000).to_f32(), 0.001);
        assert_eq!(r(27315, 100).to_f32(), 273.15);
        assert_eq!(r(-160, 9).to_f32(), -17.777779);
        assert_eq!(r(36, 10_000_000_000_000_000).to_f32(), 3.6e-15);
        assert_eq!(r(10_i128.pow(18), 1).to_f32(), 1e18);
    }

    #[test]
    fn describe_uses_scientific_notation_for_extreme_values() {
        assert_eq!(r(36 * 10_i128.pow(17), 1).describe(), "3.6⋅10¹⁸");
        assert_eq!(r(36, 10_i128.pow(16)).describe(), "3.6⋅10⁻¹⁵");
        assert_eq!(r(-2_000_000, 1).describe(), "-2⋅10⁶");
        assert_eq!(r(360_000, 1).describe(), "360000");
        assert_eq!(r(36, 10_000).describe(), "0.0036");
        assert_eq!(r(3048, 10_000).describe(), "0.3048");
        assert_eq!(r(1609344, 1000).describe(), "1609.344");
        assert_eq!(r(1, 1000).describe(), "10⁻³");
        assert_eq!(r(5, 18).describe(), "5/18");
    }

    #[test]
    fn exact_f32_only_accepts_exact_values() {
        assert_eq!(r(32, 1).exact_f32(), Some(32.0));
        assert_eq!(r(-5463, 2).exact_f32(), Some(-2731.5));
        assert_eq!(r(273150, 1).exact_f32(), Some(273150.0));
        assert_eq!(r(1, 1024).exact_f32(), Some(1.0 / 1024.0));
        assert_eq!(r(27315, 100).exact_f32(), None); // 273.15
        assert_eq!(r(-160, 9).exact_f32(), None); // -17.777…
        assert_eq!(r(16_777_217, 1).exact_f32(), None); // 2^24 + 1
    }

    #[test]
    fn from_f32_round_trips() {
        for v in [0.0_f32, 1.0, -1.0, 0.1, 273.15, 1e-30, 1e30, f32::MIN_POSITIVE] {
            let exact = Rational::from_f32(v).unwrap();
            assert_eq!(exact.to_f32(), v, "{v}");
        }
        // Tests values that don't fit into a `i128` fraction
        assert_eq!(Rational::from_f32(3.0e38), None);
        assert_eq!(Rational::from_f32(f32::from_bits(1)), None);
        assert_eq!(Rational::from_f32(f32::INFINITY), None);
    }
}
