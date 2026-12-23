//! Syntax of the `quantities!` input. See the macro docs for the grammar.

use syn::{
    Attribute, Expr, Ident, LitStr, Token, braced, bracketed,
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
};

mod kw {
    syn::custom_keyword!(quantity);
    syn::custom_keyword!(relation);
    syn::custom_keyword!(prefixes);
    syn::custom_keyword!(all);
}

/// One SI prefix.
pub struct Prefix {
    /// Name used in `prefixes: [...]`.
    pub word: &'static str,
    /// Text prepended to the unit name.
    pub name: &'static str,
    /// Text prepended to the unit symbol.
    pub symbol: &'static str,
    /// Power of ten.
    pub exp: i8,
}

const fn prefix(word: &'static str, name: &'static str, symbol: &'static str, exp: i8) -> Prefix {
    Prefix {
        word,
        name,
        symbol,
        exp,
    }
}

pub const PREFIXES: [Prefix; 16] = [
    prefix("exa", "Exa", "E", 18),
    prefix("peta", "Peta", "P", 15),
    prefix("tera", "Tera", "T", 12),
    prefix("giga", "Giga", "G", 9),
    prefix("mega", "Mega", "M", 6),
    prefix("kilo", "Kilo", "k", 3),
    prefix("hecto", "Hecto", "h", 2),
    prefix("deca", "Deca", "da", 1),
    prefix("deci", "Deci", "d", -1),
    prefix("centi", "Centi", "c", -2),
    prefix("milli", "Milli", "m", -3),
    prefix("micro", "Micro", "µ", -6),
    prefix("nano", "Nano", "n", -9),
    prefix("pico", "Pico", "p", -12),
    prefix("femto", "Femto", "f", -15),
    prefix("atto", "Atto", "a", -18),
];

pub struct Input {
    pub quantities: Vec<QuantityDecl>,
    pub relations: Vec<RelationDecl>,
}

pub struct QuantityDecl {
    pub attrs: Vec<Attribute>,
    pub name: Ident,
    pub units: Vec<UnitDecl>,
}

pub struct UnitDecl {
    pub attrs: Vec<Attribute>,
    pub name: Ident,
    pub symbol: LitStr,
    pub def: Option<Expr>,
    /// Each requested prefix, with the token that requested it (for errors).
    pub prefixes: Vec<(Ident, &'static Prefix)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Op {
    Mul,
    Div,
}

pub struct RelationDecl {
    pub out: Ident,
    pub lhs: Ident,
    pub op: Op,
    pub rhs: Ident,
}

impl Parse for Input {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut quantities = Vec::new();
        let mut relations = Vec::new();
        while !input.is_empty() {
            let attrs = input.call(Attribute::parse_outer)?;
            let lookahead = input.lookahead1();
            if lookahead.peek(kw::quantity) {
                input.parse::<kw::quantity>()?;
                let name = input.parse()?;
                let body;
                braced!(body in input);
                let mut units = Vec::new();
                while !body.is_empty() {
                    units.push(body.parse()?);
                }
                quantities.push(QuantityDecl { attrs, name, units });
            } else if lookahead.peek(kw::relation) {
                input.parse::<kw::relation>()?;
                if let Some(attr) = attrs.first() {
                    return Err(syn::Error::new_spanned(
                        attr,
                        "relations don't take attributes",
                    ));
                }
                let out = input.parse()?;
                input.parse::<Token![=]>()?;
                let lhs = input.parse()?;
                let lookahead = input.lookahead1();
                let op = if lookahead.peek(Token![*]) {
                    input.parse::<Token![*]>()?;
                    Op::Mul
                } else if lookahead.peek(Token![/]) {
                    input.parse::<Token![/]>()?;
                    Op::Div
                } else {
                    return Err(lookahead.error());
                };
                let rhs = input.parse()?;
                input.parse::<Token![;]>()?;
                relations.push(RelationDecl { out, lhs, op, rhs });
            } else {
                return Err(lookahead.error());
            }
        }
        Ok(Input {
            quantities,
            relations,
        })
    }
}

impl Parse for UnitDecl {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let name = input.parse()?;
        let symbol = input.parse()?;
        let def = if input.peek(Token![=]) {
            input.parse::<Token![=]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        let mut prefixes = Vec::new();
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
            input.parse::<kw::prefixes>()?;
            input.parse::<Token![:]>()?;
            if input.peek(kw::all) {
                let all = input.parse::<kw::all>()?;
                prefixes.extend(PREFIXES.iter().map(|p| (Ident::new(p.word, all.span), p)));
            } else {
                let list;
                bracketed!(list in input);
                for word in Punctuated::<Ident, Token![,]>::parse_terminated(&list)? {
                    let Some(p) = PREFIXES.iter().find(|p| word == p.word) else {
                        let known: Vec<_> = PREFIXES.iter().map(|p| p.word).collect();
                        return Err(syn::Error::new(
                            word.span(),
                            format!(
                                "unknown SI prefix `{word}`; expected one of: {}",
                                known.join(", ")
                            ),
                        ));
                    };
                    prefixes.push((word, p));
                }
            }
        }
        input.parse::<Token![;]>()?;
        Ok(UnitDecl {
            attrs,
            name,
            symbol,
            def,
            prefixes,
        })
    }
}
