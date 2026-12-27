//! Works out the exponents of every dimension and scale. The generated code uses these for math with an `UnknownUnit` (see `src/exponents.rs` in the `units` crate).

use std::collections::{BTreeMap, BTreeSet};

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::model::{Model, ScaleRef};
use crate::parse::Op;
use crate::rational::Rational;

/// Models a relation between quantities (`out = lhs op rhs`). Each one is an index into `Model::quantities`.
#[derive(Clone, Copy)]
pub struct Relation {
    pub out: usize,
    pub op: Op,
    pub lhs: usize,
    pub rhs: usize,
}

/// How an exponent is stored.
#[derive(Clone, Copy)]
enum Kind {
    /// Normal exponent with this many balanced ternary digits.
    Digits(u32),
    /// Exponent for a scale's offset. This is always a single digit.
    Offset,
}

/// Exponent of a base quantity. The max is ±13.
const DIMENSION: Kind = Kind::Digits(3);
/// Exponent of a scale's prime factor. The max is ±40.
const PRIME: Kind = Kind::Digits(4);
/// Exponent of a scale's power of ten. The max is ±121.
const TEN: Kind = Kind::Digits(5);

/// List of exponents.
type Exponents = Vec<(Kind, i32)>;

/// Uses `relations` to write each quantity as a product of powers of "base" quantities. Returns a list of exponents for each quantity.
///
/// Every quantity starts off as its own base. Then, each relation gets rid of one of the bases by solving for it.
/// For example, `Voltage = Current * Resistance` turns `Resistance` into `Voltage¹ ⋅ Current⁻¹`.
///
/// If a relation can't be solved, this returns its index as an error.
pub fn solve_relations(quantities: usize, relations: &[Relation]) -> Result<Vec<Vec<i32>>, usize> {
    let mut exponents: Vec<Vec<i32>> = (0..quantities).map(|q| (0..quantities).map(|b| i32::from(q == b)).collect()).collect();
    for (i, r) in relations.iter().enumerate() {
        let sign = match r.op {
            Op::Mul => 1,
            Op::Div => -1,
        };
        // Exponents of `(lhs op rhs) / out`. These need to all be zero.
        let ratio: Vec<i32> = (0..quantities).map(|b| exponents[r.lhs][b] + sign * exponents[r.rhs][b] - exponents[r.out][b]).collect();
        if ratio.iter().all(|&e| e == 0) {
            continue;
        }
        // Pick the last one so that the bases are the quantities that were declared first.
        let base = ratio.iter().rposition(|e| e.abs() == 1).ok_or(i)?;
        for quantity in &mut exponents {
            let times = quantity[base] * ratio[base];
            for (e, r) in quantity.iter_mut().zip(&ratio) {
                *e -= times * r;
            }
        }
    }
    let bases: Vec<usize> = (0..quantities).filter(|&b| exponents.iter().any(|q| q[b] != 0)).collect();
    Ok(exponents.iter().map(|q| bases.iter().map(|&b| q[b]).collect()).collect())
}

/// Returns the exponent of each prime factor of `r`. A factor of 5 is counted as `10 / 2`, so powers of ten will only have an exponent for 10.
fn factorize(r: Rational) -> BTreeMap<i128, i32> {
    let mut factors = BTreeMap::new();
    for (mut n, sign) in [(r.num, 1), (r.den, -1)] {
        let mut prime = 2;
        while n > 1 {
            if prime * prime > n {
                prime = n;
            }
            while n % prime == 0 {
                n /= prime;
                if prime == 5 {
                    *factors.entry(10).or_insert(0) += sign;
                    *factors.entry(2).or_insert(0) -= sign;
                } else {
                    *factors.entry(prime).or_insert(0) += sign;
                }
            }
            prime += 1;
        }
    }
    factors.retain(|_, e| *e != 0);
    factors
}

/// Turns a list of exponents into a list of digits. Each digit has the token that should come after it in the `exponents!` macro.
fn digits(exponents: &Exponents) -> Vec<(i32, TokenStream)> {
    let mut out = Vec::new();
    for &(kind, exponent) in exponents {
        let (count, end) = match kind {
            Kind::Digits(count) => (count, quote!(,)),
            Kind::Offset => (1, quote!(;)),
        };
        let mut rest = exponent;
        for i in 0..count {
            let digit = (rest + 1).rem_euclid(3) - 1;
            rest = (rest - digit) / 3;
            out.push((digit, if i + 1 == count { end.clone() } else { TokenStream::new() }));
        }
        assert_eq!(rest, 0, "an exponent of {exponent} doesn't fit in {count} digits. You can add more digits at the top of `units-codegen/src/exponents.rs`.");
    }
    out
}

/// Generates an `Exponents` type. This leaves off any exponents at the end that are zero.
fn exponents_tokens(digits: &[(i32, TokenStream)]) -> TokenStream {
    let len = digits.iter().rposition(|&(digit, _)| digit != 0).map_or(0, |last| {
        // Lists can only end after the last digit of an exponent.
        last + 1 + digits[last..].iter().position(|(_, end)| !end.is_empty()).unwrap_or(0)
    });
    let digits = digits[..len].iter().map(|(digit, end)| {
        let name = match digit {
            -1 => quote!(N),
            0 => quote!(Z),
            _ => quote!(P),
        };
        quote!(#name #end)
    });
    quote!(crate::exponents::exponents!(#(#digits)*))
}

/// Digits of something that can be searched for, and the node for when it is found.
type Entry = (Vec<(i32, TokenStream)>, TokenStream);

/// Generates the search tree for `entries`. The entries must all start with the same digits up to `depth`. Appends the nodes to `nodes`, and returns the root.
fn tree_tokens(prefix: &str, entries: &[&Entry], depth: usize, nodes: &mut Vec<TokenStream>) -> TokenStream {
    match entries {
        [] => return quote!(crate::exponents::Miss),
        [(digits, found)] => {
            let rest = exponents_tokens(&digits[depth..]);
            return quote!(crate::exponents::Exactly<#rest, #found>);
        }
        _ => {}
    }
    let [n, z, p] = [-1, 0, 1].map(|digit| {
        let matching: Vec<&Entry> = entries.iter().copied().filter(|(digits, _)| digits[depth].0 == digit).collect();
        tree_tokens(prefix, &matching, depth + 1, nodes)
    });
    let name = if depth == 0 { format_ident!("{prefix}Root") } else { format_ident!("{prefix}{}", nodes.len()) };
    nodes.push(quote!(crate::exponents::node!(#name: #n, #z, #p);));
    quote!(#name)
}

/// Generates the `Dimension` and `Scale` impls (which have the exponents), as well as the search trees for finding a dimension/scale from its exponents.
///
/// `scales` must have every scale that a unit or an operation between two units can have. `dim_path` and `scale_path` should return the full path of a dimension/scale.
pub fn exponent_tokens(
    m: &Model,
    scales: &BTreeSet<ScaleRef>,
    dim_path: impl Fn(Option<usize>) -> TokenStream,
    scale_path: impl Fn(ScaleRef) -> TokenStream,
) -> TokenStream {
    let mut impls = TokenStream::new();

    let bases = m.exponents.first().map_or(0, Vec::len);
    let scalar = (None, vec![0; bases]);
    let dims: Vec<Entry> = std::iter::once(scalar)
        .chain(m.exponents.iter().cloned().enumerate().map(|(q, e)| (Some(q), e)))
        .map(|(q, exponents)| {
            let digits = digits(&exponents.into_iter().map(|e| (DIMENSION, e)).collect());
            let (path, exponents) = (dim_path(q), exponents_tokens(&digits));
            impls.extend(quote! {
                impl crate::internal::Dimension for #path { type Exponents = #exponents; }
            });
            (digits, quote!(crate::exponents::FoundDim<#path>))
        })
        .collect();

    // Each scale gets an exponent for every offset and prime factor that any of the scales use.
    let values: Vec<(ScaleRef, BTreeMap<i128, i32>, Rational)> = scales.iter()
        .map(|&s| match s {
            // Results can have bigger powers of ten than what fits in a `Rational`, so this doesn't use `scale_value`.
            ScaleRef::Exp(e) => (s, BTreeMap::from([(10, i32::from(e))]), Rational::ZERO),
            ScaleRef::NamedScale(_) => {
                let (factor, offset) = m.scale_value(s);
                (s, factorize(factor), offset)
            }
        })
        .collect();
    let mut offsets: Vec<Rational> = Vec::new();
    for &(_, _, offset) in &values {
        if !offset.is_zero() && !offsets.contains(&offset) {
            offsets.push(offset);
        }
    }
    let primes: BTreeSet<i128> = values.iter().flat_map(|(_, factors, _)| factors.keys().copied()).filter(|&p| p != 10).collect();
    let mut found_scales: Vec<Entry> = Vec::new();
    for (s, factors, offset) in &values {
        let exponent = |p: i128| factors.get(&p).copied().unwrap_or(0);
        // The power of ten goes first because it's the only one that isn't zero for most scales. This keeps the lists short.
        let digits = digits(&std::iter::once((TEN, exponent(10)))
            .chain(offsets.iter().map(|o| (Kind::Offset, i32::from(o == offset))))
            .chain(primes.iter().map(|&p| (PRIME, exponent(p))))
            .collect());
        let (path, exponents) = (scale_path(*s), exponents_tokens(&digits));
        impls.extend(quote! {
            impl crate::internal::Scale for #path { type Exponents = #exponents; }
        });
        // Scales that only exist to tell apart two units have the same exponents as the normal version, so only the normal version can be found.
        if m.canonical_scale(*s) == *s {
            found_scales.push((digits, quote!(crate::exponents::FoundScale<#path>)));
        }
    }

    let mut nodes = Vec::new();
    tree_tokens("Dim", &dims.iter().collect::<Vec<_>>(), 0, &mut nodes);
    tree_tokens("Scale", &found_scales.iter().collect::<Vec<_>>(), 0, &mut nodes);
    quote! {
        #impls

        /// Search trees for finding a dimension/scale from its exponents. See `exponents::Node`.
        pub(crate) mod nodes {
            use super::{dim, scale};
            #(#nodes)*
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relations_are_solved_in_terms_of_the_first_quantities() {
        // Voltage, Current, Resistance, Power, Conductance
        let relations = [
            Relation { out: 0, op: Op::Mul, lhs: 1, rhs: 2 },
            Relation { out: 3, op: Op::Mul, lhs: 0, rhs: 1 },
            Relation { out: 4, op: Op::Div, lhs: 1, rhs: 0 },
        ];
        assert_eq!(solve_relations(5, &relations), Ok(vec![vec![1, 0], vec![0, 1], vec![1, -1], vec![1, 1], vec![-1, 1]]));
    }

    #[test]
    fn redundant_relations_do_not_change_anything() {
        let relations = [
            Relation { out: 0, op: Op::Mul, lhs: 1, rhs: 2 },
            Relation { out: 1, op: Op::Div, lhs: 0, rhs: 2 },
        ];
        assert_eq!(solve_relations(3, &relations), solve_relations(3, &relations[..1]));
    }

    #[test]
    fn unsolvable_relation_is_an_error() {
        // This would make `1` equal to `0² / 2²`, and then `0² = 2²`, which doesn't mean `0 = 2`.
        let relations = [
            Relation { out: 1, op: Op::Mul, lhs: 0, rhs: 0 },
            Relation { out: 1, op: Op::Mul, lhs: 2, rhs: 2 },
        ];
        assert_eq!(solve_relations(3, &relations), Err(1));
    }

    #[test]
    fn factorize_handles_tens_separately() {
        let factors = |num, den| factorize(Rational::new(num, den).unwrap()).into_iter().collect::<Vec<_>>();
        assert_eq!(factors(1, 1), []);
        assert_eq!(factors(1, 1000), [(10, -3)]);
        assert_eq!(factors(3600, 1), [(2, 2), (3, 2), (10, 2)]);
        assert_eq!(factors(3048, 10_000), [(2, 3), (3, 1), (10, -4), (127, 1)]);
        assert_eq!(factors(5, 9), [(2, -1), (3, -2), (10, 1)]);
    }

    #[test]
    fn digits_are_balanced_ternary() {
        let values = |exponent| digits(&vec![(DIMENSION, exponent)]).into_iter().map(|(d, _)| d).collect::<Vec<_>>();
        assert_eq!(values(0), [0, 0, 0]);
        assert_eq!(values(2), [-1, 1, 0]);
        assert_eq!(values(-3), [0, -1, 0]);
        for exponent in -13..=13 {
            assert_eq!(values(exponent).iter().rev().fold(0, |n, d| n * 3 + d), exponent);
        }
    }
}
