//! Bedrock `1.10.0` `.particle.json` parser, Molang compiler/evaluator, curve evaluator, and
//! emitter/particle runtime for modded particle emitters (`assets/<ns>/particles/**/*.particle.json`).

use crate::fast_hash::FxHashMap;
use crate::particles::{
    ColorGradient, ColorStop, Light, MAX_PARTICLES, Particle, ParticleBlendMode, ParticleEngine,
    ParticleLevel, ParticleOptions, ParticleOrientation, ParticleType, Sprite,
};
use glam::{Quat, Vec3 as FVec3};
use horizon_assets::resource_source::ResourceSource;
use horizon_core::random::{LegacyRandom, RandomSource};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

const DT: f32 = 0.05;
const DT_F64: f64 = 0.05;

// ============================================================================
// Molang Compiler & Evaluator
// ============================================================================

#[derive(Clone, Debug, PartialEq)]
pub enum MolangVar {
    ParticleAge,
    ParticleLifetime,
    ParticleRandom(u8), // 1..=4
    EmitterAge,
    EmitterLifetime,
    EmitterRandom(u8), // 1..=4
    EmitterScale,
    DigCoordU,
    DigCoordV,
    DigSizeU,
    DigSizeV,
    Curve(String),
    Unknown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MolangExpr {
    Const(f32),
    Var(MolangVar),
    Neg(Box<MolangExpr>),
    Not(Box<MolangExpr>),
    Add(Box<MolangExpr>, Box<MolangExpr>),
    Sub(Box<MolangExpr>, Box<MolangExpr>),
    Mul(Box<MolangExpr>, Box<MolangExpr>),
    Div(Box<MolangExpr>, Box<MolangExpr>),
    Lt(Box<MolangExpr>, Box<MolangExpr>),
    Le(Box<MolangExpr>, Box<MolangExpr>),
    Gt(Box<MolangExpr>, Box<MolangExpr>),
    Ge(Box<MolangExpr>, Box<MolangExpr>),
    Eq(Box<MolangExpr>, Box<MolangExpr>),
    Ne(Box<MolangExpr>, Box<MolangExpr>),
    And(Box<MolangExpr>, Box<MolangExpr>),
    Or(Box<MolangExpr>, Box<MolangExpr>),
    Ternary {
        cond: Box<MolangExpr>,
        then_expr: Box<MolangExpr>,
        else_expr: Box<MolangExpr>,
    },
    Random {
        a: Option<Box<MolangExpr>>,
        b: Option<Box<MolangExpr>>,
    },
    Sin(Box<MolangExpr>),
    Cos(Box<MolangExpr>),
    Floor(Box<MolangExpr>),
    Ceil(Box<MolangExpr>),
    Abs(Box<MolangExpr>),
    Sqrt(Box<MolangExpr>),
    Pow(Box<MolangExpr>, Box<MolangExpr>),
    Min(Box<MolangExpr>, Box<MolangExpr>),
    Max(Box<MolangExpr>, Box<MolangExpr>),
    Clamp(Box<MolangExpr>, Box<MolangExpr>, Box<MolangExpr>),
}

impl Default for MolangExpr {
    fn default() -> Self {
        Self::Const(0.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Num(f32),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Question,
    Colon,
    Comma,
    Lt,
    Le,
    Gt,
    Ge,
    EqEq,
    BangEq,
    Bang,
    AndAnd,
    OrOr,
}

fn tokenize_molang(src: &str) -> Result<Vec<Token>, String> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut has_dot = b == b'.';
            i += 1;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == b'.' && !has_dot {
                    has_dot = true;
                    i += 1;
                } else if (c == b'e' || c == b'E')
                    && i + 1 < bytes.len()
                    && (bytes[i + 1].is_ascii_digit()
                        || ((bytes[i + 1] == b'+' || bytes[i + 1] == b'-')
                            && i + 2 < bytes.len()
                            && bytes[i + 2].is_ascii_digit()))
                {
                    i += 1;
                    if bytes[i] == b'+' || bytes[i] == b'-' {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            let num: f32 = src[start..i]
                .parse()
                .map_err(|_| format!("invalid Molang number '{}'", &src[start..i]))?;
            tokens.push(Token::Num(num));
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            tokens.push(Token::Ident(src[start..i].to_ascii_lowercase()));
            continue;
        }
        let two = bytes.get(i..i + 2);
        match two {
            Some(b"<=") => {
                tokens.push(Token::Le);
                i += 2;
                continue;
            }
            Some(b">=") => {
                tokens.push(Token::Ge);
                i += 2;
                continue;
            }
            Some(b"==") => {
                tokens.push(Token::EqEq);
                i += 2;
                continue;
            }
            Some(b"!=") => {
                tokens.push(Token::BangEq);
                i += 2;
                continue;
            }
            Some(b"&&") => {
                tokens.push(Token::AndAnd);
                i += 2;
                continue;
            }
            Some(b"||") => {
                tokens.push(Token::OrOr);
                i += 2;
                continue;
            }
            _ => {}
        }
        let tok = match b {
            b'+' => Token::Plus,
            b'-' => Token::Minus,
            b'*' => Token::Star,
            b'/' => Token::Slash,
            b'(' => Token::LParen,
            b')' => Token::RParen,
            b'?' => Token::Question,
            b':' => Token::Colon,
            b',' => Token::Comma,
            b'<' => Token::Lt,
            b'>' => Token::Gt,
            b'!' => Token::Bang,
            _ => {
                return Err(format!(
                    "unexpected character '{}' in Molang '{}'",
                    b as char, src
                ));
            }
        };
        tokens.push(tok);
        i += 1;
    }
    Ok(tokens)
}

fn classify_var(ident: &str, curve_names: &[String]) -> MolangVar {
    let bare = ident
        .strip_prefix("variable.")
        .or_else(|| ident.strip_prefix("v."))
        .unwrap_or(ident);
    let canonical_var = format!("variable.{bare}");
    if curve_names
        .iter()
        .any(|c| c == &canonical_var || c == ident)
    {
        return MolangVar::Curve(canonical_var);
    }
    match bare {
        "particle_age" => MolangVar::ParticleAge,
        "particle_lifetime" => MolangVar::ParticleLifetime,
        "particle_random_1" => MolangVar::ParticleRandom(1),
        "particle_random_2" => MolangVar::ParticleRandom(2),
        "particle_random_3" => MolangVar::ParticleRandom(3),
        "particle_random_4" => MolangVar::ParticleRandom(4),
        "emitter_age" => MolangVar::EmitterAge,
        "emitter_lifetime" => MolangVar::EmitterLifetime,
        "emitter_random_1" => MolangVar::EmitterRandom(1),
        "emitter_random_2" => MolangVar::EmitterRandom(2),
        "emitter_random_3" => MolangVar::EmitterRandom(3),
        "emitter_random_4" => MolangVar::EmitterRandom(4),
        // `emiiter` is an observed typo for `emitter` in ec_ad (`lushsaur_roar.particle.json`).
        "emitter" | "emiiter" => MolangVar::EmitterScale,
        "dig_particle_texture_coordinate.u" => MolangVar::DigCoordU,
        "dig_particle_texture_coordinate.v" => MolangVar::DigCoordV,
        "dig_particle_texture_size.u" => MolangVar::DigSizeU,
        "dig_particle_texture_size.v" => MolangVar::DigSizeV,
        _ => MolangVar::Unknown,
    }
}

struct MolangParser<'a> {
    tokens: &'a [Token],
    pos: usize,
    curves: &'a [String],
}

impl<'a> MolangParser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn parse_ternary(&mut self) -> Result<MolangExpr, String> {
        let cond = self.parse_or()?;
        if matches!(self.peek(), Some(Token::Question)) {
            self.pos += 1;
            let then_expr = self.parse_ternary()?;
            if !matches!(self.next(), Some(Token::Colon)) {
                return Err("expected ':' in Molang ternary".into());
            }
            let else_expr = self.parse_ternary()?;
            return Ok(MolangExpr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            });
        }
        Ok(cond)
    }

    fn parse_or(&mut self) -> Result<MolangExpr, String> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Some(Token::OrOr)) {
            self.pos += 1;
            let rhs = self.parse_and()?;
            lhs = MolangExpr::Or(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<MolangExpr, String> {
        let mut lhs = self.parse_cmp()?;
        while matches!(self.peek(), Some(Token::AndAnd)) {
            self.pos += 1;
            let rhs = self.parse_cmp()?;
            lhs = MolangExpr::And(Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<MolangExpr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Token::Lt) => 0,
                Some(Token::Le) => 1,
                Some(Token::Gt) => 2,
                Some(Token::Ge) => 3,
                Some(Token::EqEq) => 4,
                Some(Token::BangEq) => 5,
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_add()?;
            lhs = match op {
                0 => MolangExpr::Lt(Box::new(lhs), Box::new(rhs)),
                1 => MolangExpr::Le(Box::new(lhs), Box::new(rhs)),
                2 => MolangExpr::Gt(Box::new(lhs), Box::new(rhs)),
                3 => MolangExpr::Ge(Box::new(lhs), Box::new(rhs)),
                4 => MolangExpr::Eq(Box::new(lhs), Box::new(rhs)),
                _ => MolangExpr::Ne(Box::new(lhs), Box::new(rhs)),
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<MolangExpr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            match self.peek() {
                Some(Token::Plus) => {
                    self.pos += 1;
                    let rhs = self.parse_mul()?;
                    lhs = MolangExpr::Add(Box::new(lhs), Box::new(rhs));
                }
                Some(Token::Minus) => {
                    self.pos += 1;
                    let rhs = self.parse_mul()?;
                    lhs = MolangExpr::Sub(Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<MolangExpr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = MolangExpr::Mul(Box::new(lhs), Box::new(rhs));
                }
                Some(Token::Slash) => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = MolangExpr::Div(Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<MolangExpr, String> {
        match self.peek() {
            Some(Token::Minus) => {
                self.pos += 1;
                Ok(MolangExpr::Neg(Box::new(self.parse_unary()?)))
            }
            Some(Token::Plus) => {
                self.pos += 1;
                self.parse_unary()
            }
            Some(Token::Bang) => {
                self.pos += 1;
                Ok(MolangExpr::Not(Box::new(self.parse_unary()?)))
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<MolangExpr, String> {
        match self.next() {
            Some(Token::Num(n)) => Ok(MolangExpr::Const(n)),
            Some(Token::LParen) => {
                let expr = self.parse_ternary()?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err("expected ')' in Molang expression".into());
                }
                Ok(expr)
            }
            Some(Token::Ident(name)) => {
                if matches!(self.peek(), Some(Token::LParen)) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_ternary()?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(format!("expected ')' after call to '{name}'"));
                    }
                    self.build_call(&name, args)
                } else {
                    Ok(MolangExpr::Var(classify_var(&name, self.curves)))
                }
            }
            other => Err(format!("unexpected token {other:?} in Molang expression")),
        }
    }

    fn build_call(&self, name: &str, mut args: Vec<MolangExpr>) -> Result<MolangExpr, String> {
        let pop1 = |args: &mut Vec<MolangExpr>| -> Result<MolangExpr, String> {
            if args.is_empty() {
                Err(format!("Molang '{name}' requires at least 1 argument"))
            } else {
                Ok(args.remove(0))
            }
        };
        let pop2 = |args: &mut Vec<MolangExpr>| -> Result<(MolangExpr, MolangExpr), String> {
            if args.len() < 2 {
                Err(format!("Molang '{name}' requires 2 arguments"))
            } else {
                let a = args.remove(0);
                let b = args.remove(0);
                Ok((a, b))
            }
        };
        match name {
            "math.random" => {
                let a = if !args.is_empty() {
                    Some(Box::new(args.remove(0)))
                } else {
                    None
                };
                let b = if !args.is_empty() {
                    Some(Box::new(args.remove(0)))
                } else {
                    None
                };
                Ok(MolangExpr::Random { a, b })
            }
            "math.sin" => Ok(MolangExpr::Sin(Box::new(pop1(&mut args)?))),
            "math.cos" => Ok(MolangExpr::Cos(Box::new(pop1(&mut args)?))),
            "math.floor" => Ok(MolangExpr::Floor(Box::new(pop1(&mut args)?))),
            "math.ceil" => Ok(MolangExpr::Ceil(Box::new(pop1(&mut args)?))),
            "math.abs" => Ok(MolangExpr::Abs(Box::new(pop1(&mut args)?))),
            "math.sqrt" => Ok(MolangExpr::Sqrt(Box::new(pop1(&mut args)?))),
            "math.pow" => {
                let (a, b) = pop2(&mut args)?;
                Ok(MolangExpr::Pow(Box::new(a), Box::new(b)))
            }
            "math.min" => {
                let (a, b) = pop2(&mut args)?;
                Ok(MolangExpr::Min(Box::new(a), Box::new(b)))
            }
            "math.max" => {
                let (a, b) = pop2(&mut args)?;
                Ok(MolangExpr::Max(Box::new(a), Box::new(b)))
            }
            "math.clamp" => {
                if args.len() < 3 {
                    return Err("Molang 'math.clamp' requires 3 arguments".into());
                }
                let v = args.remove(0);
                let lo = args.remove(0);
                let hi = args.remove(0);
                Ok(MolangExpr::Clamp(Box::new(v), Box::new(lo), Box::new(hi)))
            }
            _ => Err(format!("unsupported Molang function '{name}'")),
        }
    }
}

impl MolangExpr {
    pub fn parse(src: &str, curve_names: &[String]) -> Result<Self, String> {
        let tokens = tokenize_molang(src)?;
        if tokens.is_empty() {
            return Ok(Self::Const(0.0));
        }
        let mut parser = MolangParser {
            tokens: &tokens,
            pos: 0,
            curves: curve_names,
        };
        let expr = parser.parse_ternary()?;
        if parser.pos < parser.tokens.len() {
            return Err(format!(
                "trailing tokens {:?} in Molang '{}'",
                &parser.tokens[parser.pos..],
                src
            ));
        }
        Ok(expr)
    }

    pub fn eval(&self, ctx: &mut MolangContext<'_>) -> f32 {
        self.eval_depth(ctx, 0)
    }

    pub fn uses_emitter_scale(&self) -> bool {
        match self {
            Self::Const(_) => false,
            Self::Var(v) => matches!(v, MolangVar::EmitterScale),
            Self::Neg(a)
            | Self::Not(a)
            | Self::Sin(a)
            | Self::Cos(a)
            | Self::Floor(a)
            | Self::Ceil(a)
            | Self::Abs(a)
            | Self::Sqrt(a) => a.uses_emitter_scale(),
            Self::Add(a, b)
            | Self::Sub(a, b)
            | Self::Mul(a, b)
            | Self::Div(a, b)
            | Self::Lt(a, b)
            | Self::Le(a, b)
            | Self::Gt(a, b)
            | Self::Ge(a, b)
            | Self::Eq(a, b)
            | Self::Ne(a, b)
            | Self::And(a, b)
            | Self::Or(a, b)
            | Self::Pow(a, b)
            | Self::Min(a, b)
            | Self::Max(a, b) => a.uses_emitter_scale() || b.uses_emitter_scale(),
            Self::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                cond.uses_emitter_scale()
                    || then_expr.uses_emitter_scale()
                    || else_expr.uses_emitter_scale()
            }
            Self::Random { a, b } => {
                a.as_deref().is_some_and(Self::uses_emitter_scale)
                    || b.as_deref().is_some_and(Self::uses_emitter_scale)
            }
            Self::Clamp(v, lo, hi) => {
                v.uses_emitter_scale() || lo.uses_emitter_scale() || hi.uses_emitter_scale()
            }
        }
    }

    fn eval_depth(&self, ctx: &mut MolangContext<'_>, depth: u8) -> f32 {
        if depth > 16 {
            return 0.0;
        }
        match self {
            Self::Const(v) => *v,
            Self::Var(v) => match v {
                MolangVar::ParticleAge => ctx.particle_age,
                MolangVar::ParticleLifetime => ctx.particle_lifetime,
                MolangVar::ParticleRandom(i) => {
                    ctx.particle_random[(*i as usize).saturating_sub(1).min(3)]
                }
                MolangVar::EmitterAge => ctx.emitter_age,
                MolangVar::EmitterLifetime => ctx.emitter_lifetime,
                MolangVar::EmitterRandom(i) => {
                    ctx.emitter_random[(*i as usize).saturating_sub(1).min(3)]
                }
                MolangVar::EmitterScale => ctx.emitter_scale,
                MolangVar::DigCoordU => ctx.dig_uv[0],
                MolangVar::DigCoordV => ctx.dig_uv[1],
                MolangVar::DigSizeU => ctx.dig_uv[2] - ctx.dig_uv[0],
                MolangVar::DigSizeV => ctx.dig_uv[3] - ctx.dig_uv[1],
                MolangVar::Curve(name) => ctx
                    .curves
                    .get(name)
                    .map_or(0.0, |c| c.eval_depth(ctx, depth + 1)),
                MolangVar::Unknown => 0.0,
            },
            Self::Neg(a) => -a.eval_depth(ctx, depth),
            Self::Not(a) => {
                if a.eval_depth(ctx, depth) == 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Add(a, b) => a.eval_depth(ctx, depth) + b.eval_depth(ctx, depth),
            Self::Sub(a, b) => a.eval_depth(ctx, depth) - b.eval_depth(ctx, depth),
            Self::Mul(a, b) => a.eval_depth(ctx, depth) * b.eval_depth(ctx, depth),
            Self::Div(a, b) => {
                let d = b.eval_depth(ctx, depth);
                if d.abs() < 1.0e-9 {
                    0.0
                } else {
                    a.eval_depth(ctx, depth) / d
                }
            }
            Self::Lt(a, b) => {
                if a.eval_depth(ctx, depth) < b.eval_depth(ctx, depth) {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Le(a, b) => {
                if a.eval_depth(ctx, depth) <= b.eval_depth(ctx, depth) {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Gt(a, b) => {
                if a.eval_depth(ctx, depth) > b.eval_depth(ctx, depth) {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Ge(a, b) => {
                if a.eval_depth(ctx, depth) >= b.eval_depth(ctx, depth) {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Eq(a, b) => {
                if (a.eval_depth(ctx, depth) - b.eval_depth(ctx, depth)).abs() < 1.0e-6 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Ne(a, b) => {
                if (a.eval_depth(ctx, depth) - b.eval_depth(ctx, depth)).abs() >= 1.0e-6 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::And(a, b) => {
                if a.eval_depth(ctx, depth) != 0.0 && b.eval_depth(ctx, depth) != 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Or(a, b) => {
                if a.eval_depth(ctx, depth) != 0.0 || b.eval_depth(ctx, depth) != 0.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if cond.eval_depth(ctx, depth) != 0.0 {
                    then_expr.eval_depth(ctx, depth)
                } else {
                    else_expr.eval_depth(ctx, depth)
                }
            }
            Self::Random { a, b } => {
                let r = ctx.random.next_float();
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let va = a.eval_depth(ctx, depth);
                        let vb = b.eval_depth(ctx, depth);
                        let (lo, hi) = if va <= vb { (va, vb) } else { (vb, va) };
                        lo + r * (hi - lo)
                    }
                    (Some(a), None) => r * a.eval_depth(ctx, depth),
                    _ => r,
                }
            }
            Self::Sin(a) => a.eval_depth(ctx, depth).to_radians().sin(),
            Self::Cos(a) => a.eval_depth(ctx, depth).to_radians().cos(),
            Self::Floor(a) => a.eval_depth(ctx, depth).floor(),
            Self::Ceil(a) => a.eval_depth(ctx, depth).ceil(),
            Self::Abs(a) => a.eval_depth(ctx, depth).abs(),
            Self::Sqrt(a) => a.eval_depth(ctx, depth).max(0.0).sqrt(),
            Self::Pow(a, b) => {
                let base = a.eval_depth(ctx, depth);
                let exp = b.eval_depth(ctx, depth);
                let res = base.powf(exp);
                if res.is_finite() { res } else { 0.0 }
            }
            Self::Min(a, b) => a.eval_depth(ctx, depth).min(b.eval_depth(ctx, depth)),
            Self::Max(a, b) => a.eval_depth(ctx, depth).max(b.eval_depth(ctx, depth)),
            Self::Clamp(v, lo, hi) => {
                let val = v.eval_depth(ctx, depth);
                let lo_v = lo.eval_depth(ctx, depth);
                let hi_v = hi.eval_depth(ctx, depth);
                if lo_v.is_nan() || hi_v.is_nan() {
                    if val.is_finite() { val } else { 0.0 }
                } else {
                    let (min_v, max_v) = if lo_v <= hi_v {
                        (lo_v, hi_v)
                    } else {
                        (hi_v, lo_v)
                    };
                    if val.is_nan() {
                        0.0
                    } else {
                        val.clamp(min_v, max_v)
                    }
                }
            }
        }
    }
}

pub struct MolangContext<'a> {
    pub particle_age: f32,
    pub particle_lifetime: f32,
    pub particle_random: [f32; 4],
    pub emitter_age: f32,
    pub emitter_lifetime: f32,
    pub emitter_random: [f32; 4],
    pub emitter_scale: f32,
    pub dig_uv: [f32; 4],
    pub curves: &'a BTreeMap<String, BedrockCurve>,
    pub random: &'a mut LegacyRandom,
}

// ============================================================================
// Curves
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveType {
    Linear,
    CatmullRom,
}

#[derive(Clone, Debug)]
pub struct BedrockCurve {
    pub kind: CurveType,
    pub input: MolangExpr,
    pub horizontal_range: MolangExpr,
    pub nodes: Vec<f32>,
}

impl BedrockCurve {
    pub fn eval(&self, ctx: &mut MolangContext<'_>) -> f32 {
        self.eval_depth(ctx, 0)
    }

    fn eval_depth(&self, ctx: &mut MolangContext<'_>, depth: u8) -> f32 {
        if self.nodes.is_empty() {
            return 0.0;
        }
        if self.nodes.len() == 1 {
            return self.nodes[0];
        }
        let range = self.horizontal_range.eval_depth(ctx, depth);
        let t = if range.is_finite() && range.abs() > 1.0e-6 {
            let ratio = self.input.eval_depth(ctx, depth) / range;
            if ratio.is_finite() {
                ratio.clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        let n = self.nodes.len();
        match self.kind {
            CurveType::Linear => {
                let scaled = t * (n - 1) as f32;
                let idx = (scaled.floor() as usize).min(n - 2);
                let frac = scaled - idx as f32;
                self.nodes[idx] + (self.nodes[idx + 1] - self.nodes[idx]) * frac
            }
            CurveType::CatmullRom => {
                if n == 2 {
                    return self.nodes[0] + (self.nodes[1] - self.nodes[0]) * t;
                }
                let (p0, p1, p2, p3, u) = if n == 3 {
                    let scaled = t * 2.0;
                    let seg = (scaled.floor() as usize).min(1);
                    let local_t = (scaled - seg as f32).clamp(0.0, 1.0);
                    if seg == 0 {
                        (
                            self.nodes[0],
                            self.nodes[0],
                            self.nodes[1],
                            self.nodes[2],
                            local_t,
                        )
                    } else {
                        (
                            self.nodes[0],
                            self.nodes[1],
                            self.nodes[2],
                            self.nodes[2],
                            local_t,
                        )
                    }
                } else {
                    let segs = (n - 3) as f32;
                    let scaled = t * segs;
                    let seg = (scaled.floor() as usize).min(n - 4);
                    let local_t = (scaled - seg as f32).clamp(0.0, 1.0);
                    (
                        self.nodes[seg],
                        self.nodes[seg + 1],
                        self.nodes[seg + 2],
                        self.nodes[seg + 3],
                        local_t,
                    )
                };
                0.5 * ((2.0 * p1)
                    + (-p0 + p2) * u
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * (u * u)
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * (u * u * u))
            }
        }
    }
}

// ============================================================================
// Definitions & Parsing (Bedrock 1.10.0)
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BedrockMaterial {
    Alpha,
    Blend,
    Add,
}

impl BedrockMaterial {
    pub fn to_blend_mode(self) -> ParticleBlendMode {
        match self {
            Self::Alpha => ParticleBlendMode::Opaque,
            Self::Blend => ParticleBlendMode::Translucent,
            Self::Add => ParticleBlendMode::Additive,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BedrockTexture {
    Sprite(String),
    AstemirLibParticles,
    Terrain,
}

#[derive(Clone, Debug)]
pub enum EmitterRate {
    Steady {
        spawn_rate: MolangExpr,
        max_particles: MolangExpr,
    },
    Instant {
        num_particles: MolangExpr,
    },
    Manual {
        max_particles: MolangExpr,
    },
}

#[derive(Clone, Debug)]
pub enum EmitterLifetime {
    Once {
        active_time: MolangExpr,
    },
    Looping {
        active_time: MolangExpr,
        sleep_time: MolangExpr,
    },
    Expression {
        activation: MolangExpr,
        expiration: MolangExpr,
    },
}

#[derive(Clone, Debug)]
pub enum ShapeDirection {
    Outwards,
    Inwards,
    Vec([MolangExpr; 3]),
}

#[derive(Clone, Debug)]
pub enum EmitterShape {
    Point {
        offset: [MolangExpr; 3],
        direction: ShapeDirection,
    },
    Box {
        offset: [MolangExpr; 3],
        half_dimensions: [MolangExpr; 3],
        surface_only: bool,
        direction: ShapeDirection,
    },
    Disc {
        offset: [MolangExpr; 3],
        radius: MolangExpr,
        plane_normal: [MolangExpr; 3],
        surface_only: bool,
        direction: ShapeDirection,
    },
    Sphere {
        offset: [MolangExpr; 3],
        radius: MolangExpr,
        surface_only: bool,
        direction: ShapeDirection,
    },
}

#[derive(Clone, Debug)]
pub struct CollisionConfig {
    pub collision_drag: f32,
    pub restitution: f32,
    pub radius: f32,
    pub expire_on_contact: bool,
    pub events: Vec<(String, f32)>,
}

#[derive(Clone, Debug)]
pub struct FlipbookConfig {
    pub base_uv: [MolangExpr; 2],
    pub size_uv: [f32; 2],
    pub step_uv: [f32; 2],
    pub frames_per_second: f32,
    pub max_frame: MolangExpr,
    pub stretch_to_lifetime: bool,
    pub looping: bool,
}

#[derive(Clone, Debug)]
pub enum UvConfig {
    Full,
    Static {
        texture_width: f32,
        texture_height: f32,
        uv: [MolangExpr; 2],
        uv_size: [MolangExpr; 2],
    },
    Flipbook {
        texture_width: f32,
        texture_height: f32,
        flipbook: FlipbookConfig,
    },
}

#[derive(Clone, Debug)]
pub enum TintConfig {
    None,
    Static([MolangExpr; 4]),
    Gradient {
        interpolant: Option<MolangExpr>,
        gradient: ColorGradient,
    },
}

#[derive(Clone, Debug)]
pub struct EventEffect {
    pub effect: String,
    pub is_emitter: bool,
}

#[derive(Clone, Debug)]
pub struct BedrockParticleDef {
    pub identifier: String,
    pub material: BedrockMaterial,
    pub raw_texture: String,
    pub texture: BedrockTexture,
    pub curves: BTreeMap<String, BedrockCurve>,
    pub events: HashMap<String, Vec<EventEffect>>,
    pub emitter_rate: EmitterRate,
    pub emitter_lifetime: EmitterLifetime,
    pub emitter_creation_events: Vec<String>,
    pub emitter_expiration_events: Vec<String>,
    pub local_position: bool,
    pub local_rotation: bool,
    pub emitter_shape: EmitterShape,
    pub max_lifetime: MolangExpr,
    pub particle_expiration_expr: Option<MolangExpr>,
    pub particle_creation_events: Vec<String>,
    pub particle_expiration_events: Vec<String>,
    pub expire_if_in_blocks: Vec<String>,
    pub expire_if_not_in_blocks: Vec<String>,
    pub initial_speed: [MolangExpr; 3],
    pub initial_speed_is_scalar: bool,
    pub initial_rotation: Option<MolangExpr>,
    pub initial_rotation_rate: Option<MolangExpr>,
    pub linear_acceleration: [MolangExpr; 3],
    pub linear_drag: MolangExpr,
    pub rotation_acceleration: Option<MolangExpr>,
    pub rotation_drag: Option<MolangExpr>,
    pub parametric_rotation: Option<MolangExpr>,
    pub parametric_relative_position: Option<[MolangExpr; 3]>,
    pub parametric_direction: Option<[MolangExpr; 3]>,
    pub collision: Option<CollisionConfig>,
    pub size: [MolangExpr; 2],
    pub facing_camera_mode: String,
    pub uv: UvConfig,
    pub tint: TintConfig,
    pub has_lighting: bool,
    pub uses_emitter_scale_var: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawNumOrStr {
    Num(f32),
    Str(String),
}

impl RawNumOrStr {
    fn compile(&self, curves: &[String], uses_emitter: &mut bool) -> Result<MolangExpr, String> {
        match self {
            Self::Num(n) => Ok(MolangExpr::Const(*n)),
            Self::Str(s) => {
                let expr = MolangExpr::parse(s, curves)?;
                if expr.uses_emitter_scale() {
                    *uses_emitter = true;
                }
                Ok(expr)
            }
        }
    }
}

fn compile_opt_val(
    val: Option<&serde_json::Value>,
    default: f32,
    curves: &[String],
    uses_emitter: &mut bool,
) -> Result<MolangExpr, String> {
    let Some(v) = val else {
        return Ok(MolangExpr::Const(default));
    };
    let parsed: RawNumOrStr =
        serde_json::from_value(v.clone()).map_err(|e| format!("invalid Molang value {v}: {e}"))?;
    parsed.compile(curves, uses_emitter)
}

fn compile_vec3(
    val: Option<&serde_json::Value>,
    default: [f32; 3],
    curves: &[String],
    uses_emitter: &mut bool,
) -> Result<[MolangExpr; 3], String> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Ok(default.map(MolangExpr::Const));
    };
    if arr.len() != 3 {
        return Err(format!("expected 3-element array, got {}", arr.len()));
    }
    Ok([
        compile_opt_val(Some(&arr[0]), default[0], curves, uses_emitter)?,
        compile_opt_val(Some(&arr[1]), default[1], curves, uses_emitter)?,
        compile_opt_val(Some(&arr[2]), default[2], curves, uses_emitter)?,
    ])
}

fn compile_vec2(
    val: Option<&serde_json::Value>,
    default: [f32; 2],
    curves: &[String],
    uses_emitter: &mut bool,
) -> Result<[MolangExpr; 2], String> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Ok(default.map(MolangExpr::Const));
    };
    if arr.len() != 2 {
        return Err(format!("expected 2-element array, got {}", arr.len()));
    }
    Ok([
        compile_opt_val(Some(&arr[0]), default[0], curves, uses_emitter)?,
        compile_opt_val(Some(&arr[1]), default[1], curves, uses_emitter)?,
    ])
}

fn parse_one_or_many_strings(val: Option<&serde_json::Value>) -> Vec<String> {
    match val {
        Some(serde_json::Value::String(s)) => vec![s.clone()],
        Some(serde_json::Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_hex_color(hex: &str) -> Result<[f32; 4], String> {
    let s = hex.trim().trim_start_matches('#');
    let u = u32::from_str_radix(s, 16).map_err(|_| format!("invalid hex color '{hex}'"))?;
    match s.len() {
        8 => Ok([
            ((u >> 16) & 0xFF) as f32 / 255.0,
            ((u >> 8) & 0xFF) as f32 / 255.0,
            (u & 0xFF) as f32 / 255.0,
            ((u >> 24) & 0xFF) as f32 / 255.0,
        ]),
        6 => Ok([
            ((u >> 16) & 0xFF) as f32 / 255.0,
            ((u >> 8) & 0xFF) as f32 / 255.0,
            (u & 0xFF) as f32 / 255.0,
            1.0,
        ]),
        _ => Err(format!("invalid hex color length '{hex}'")),
    }
}

pub fn resolve_bedrock_texture(raw: &str) -> BedrockTexture {
    if raw == "atlas.terrain" {
        return BedrockTexture::Terrain;
    }
    if raw == "astemirlib_re:textures/emitter/particles" {
        return BedrockTexture::AstemirLibParticles;
    }
    if raw == "textures/eternal/archies-dinos/particle/smoke" {
        return BedrockTexture::Sprite("ec_ad:emitter/smoke".to_owned());
    }
    let clean = raw.trim_end_matches(".png");
    if let Some((ns, path)) = clean.split_once(':') {
        let rel = path.strip_prefix("textures/").unwrap_or(path);
        if ns == "minecraft" {
            BedrockTexture::Sprite(rel.to_owned())
        } else {
            BedrockTexture::Sprite(format!("{ns}:{rel}"))
        }
    } else {
        let rel = clean.strip_prefix("textures/").unwrap_or(clean);
        BedrockTexture::Sprite(rel.to_owned())
    }
}

fn parse_direction(
    val: Option<&serde_json::Value>,
    default_outwards: bool,
    curves: &[String],
    uses_emitter: &mut bool,
) -> Result<ShapeDirection, String> {
    match val {
        None => Ok(if default_outwards {
            ShapeDirection::Outwards
        } else {
            ShapeDirection::Vec([
                MolangExpr::Const(0.0),
                MolangExpr::Const(0.0),
                MolangExpr::Const(0.0),
            ])
        }),
        Some(serde_json::Value::String(s)) if s == "outwards" => Ok(ShapeDirection::Outwards),
        Some(serde_json::Value::String(s)) if s == "inwards" => Ok(ShapeDirection::Inwards),
        Some(v) if v.is_array() => Ok(ShapeDirection::Vec(compile_vec3(
            Some(v),
            [0.0; 3],
            curves,
            uses_emitter,
        )?)),
        Some(other) => Err(format!("invalid shape direction: {other}")),
    }
}

fn collect_event_effects(val: &serde_json::Value, out: &mut Vec<EventEffect>) {
    if let Some(pe) = val.get("particle_effect")
        && let Some(effect) = pe.get("effect").and_then(|v| v.as_str())
    {
        let is_emitter = pe
            .get("type")
            .and_then(|v| v.as_str())
            .is_some_and(|t| t == "emitter");
        out.push(EventEffect {
            effect: effect.to_owned(),
            is_emitter,
        });
    }
    if let Some(seq) = val.get("sequence").and_then(|v| v.as_array()) {
        for item in seq {
            collect_event_effects(item, out);
        }
    }
}

impl BedrockParticleDef {
    pub fn parse(src: &str) -> Result<Self, String> {
        Self::parse_slice(src.as_bytes())
    }

    pub fn parse_slice(bytes: &[u8]) -> Result<Self, String> {
        let root: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| format!("invalid JSON: {e}"))?;
        let version = root
            .get("format_version")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !version.starts_with("1.10") && version != "1.10.0" {
            return Err(format!("unsupported format_version '{version}'"));
        }
        let effect = root
            .get("particle_effect")
            .ok_or("missing 'particle_effect'")?;
        let desc = effect.get("description").ok_or("missing 'description'")?;
        let identifier = desc
            .get("identifier")
            .and_then(|v| v.as_str())
            .ok_or("missing 'description.identifier'")?
            .to_owned();
        let render_params = desc
            .get("basic_render_parameters")
            .ok_or("missing 'basic_render_parameters'")?;
        let material = match render_params
            .get("material")
            .and_then(|v| v.as_str())
            .unwrap_or("particles_alpha")
        {
            "particles_add" => BedrockMaterial::Add,
            "particles_blend" => BedrockMaterial::Blend,
            "particles_alpha" | "particles_opaque" => BedrockMaterial::Alpha,
            other => return Err(format!("unknown material '{other}'")),
        };
        let raw_texture = render_params
            .get("texture")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let texture = resolve_bedrock_texture(&raw_texture);

        // Curves (first pass collects names so expressions can reference any curve).
        let mut curve_names = Vec::new();
        if let Some(curves_obj) = effect.get("curves").and_then(|v| v.as_object()) {
            for k in curves_obj.keys() {
                let lower = k.to_ascii_lowercase();
                let canonical = if lower.starts_with("variable.") {
                    lower
                } else if let Some(rest) = lower.strip_prefix("v.") {
                    format!("variable.{rest}")
                } else {
                    format!("variable.{lower}")
                };
                curve_names.push(canonical);
            }
        }

        let mut uses_emitter_scale_var = false;
        let mut curves = BTreeMap::new();
        if let Some(curves_obj) = effect.get("curves").and_then(|v| v.as_object()) {
            for (raw_name, curve_val) in curves_obj {
                let lower = raw_name.to_ascii_lowercase();
                let canonical = if lower.starts_with("variable.") {
                    lower
                } else if let Some(rest) = lower.strip_prefix("v.") {
                    format!("variable.{rest}")
                } else {
                    format!("variable.{lower}")
                };
                let kind = match curve_val
                    .get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("linear")
                {
                    "catmull_rom" => CurveType::CatmullRom,
                    _ => CurveType::Linear,
                };
                let input = compile_opt_val(
                    curve_val.get("input"),
                    0.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let horizontal_range = compile_opt_val(
                    curve_val.get("horizontal_range"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let nodes: Vec<f32> = curve_val
                    .get("nodes")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|n| n.as_f64().map(|f| f as f32))
                            .collect()
                    })
                    .unwrap_or_default();
                curves.insert(
                    canonical,
                    BedrockCurve {
                        kind,
                        input,
                        horizontal_range,
                        nodes,
                    },
                );
            }
        }

        // Events
        let mut events = HashMap::new();
        if let Some(ev_obj) = effect.get("events").and_then(|v| v.as_object()) {
            for (name, ev_val) in ev_obj {
                let mut list = Vec::new();
                collect_event_effects(ev_val, &mut list);
                events.insert(name.clone(), list);
            }
        }

        let comps = effect
            .get("components")
            .and_then(|v| v.as_object())
            .ok_or("missing 'components'")?;

        // Emitter rate
        let emitter_rate = if let Some(c) = comps.get("minecraft:emitter_rate_instant") {
            EmitterRate::Instant {
                num_particles: compile_opt_val(
                    c.get("num_particles"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_rate_manual") {
            EmitterRate::Manual {
                max_particles: compile_opt_val(
                    c.get("max_particles"),
                    50.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_rate_steady") {
            EmitterRate::Steady {
                spawn_rate: compile_opt_val(
                    c.get("spawn_rate"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                max_particles: compile_opt_val(
                    c.get("max_particles"),
                    50.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else {
            EmitterRate::Instant {
                num_particles: MolangExpr::Const(1.0),
            }
        };

        // Emitter lifetime
        let emitter_lifetime = if let Some(c) = comps.get("minecraft:emitter_lifetime_looping") {
            EmitterLifetime::Looping {
                active_time: compile_opt_val(
                    c.get("active_time"),
                    10.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                sleep_time: compile_opt_val(
                    c.get("sleep_time"),
                    0.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_lifetime_expression") {
            EmitterLifetime::Expression {
                activation: compile_opt_val(
                    c.get("activation_expression"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                expiration: compile_opt_val(
                    c.get("expiration_expression"),
                    0.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_lifetime_once") {
            EmitterLifetime::Once {
                active_time: compile_opt_val(
                    c.get("active_time"),
                    10.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else {
            EmitterLifetime::Once {
                active_time: MolangExpr::Const(1.0),
            }
        };

        let mut emitter_creation_events = Vec::new();
        let mut emitter_expiration_events = Vec::new();
        if let Some(c) = comps.get("minecraft:emitter_lifetime_events") {
            emitter_creation_events = parse_one_or_many_strings(c.get("creation_event"));
            emitter_expiration_events = parse_one_or_many_strings(c.get("expiration_event"));
        }

        let (local_position, local_rotation) = comps
            .get("minecraft:emitter_local_space")
            .map(|c| {
                (
                    c.get("position").and_then(|v| v.as_bool()).unwrap_or(false),
                    c.get("rotation").and_then(|v| v.as_bool()).unwrap_or(false),
                )
            })
            .unwrap_or((false, false));

        // Emitter shape
        let emitter_shape = if let Some(c) = comps.get("minecraft:emitter_shape_box") {
            EmitterShape::Box {
                offset: compile_vec3(
                    c.get("offset"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                half_dimensions: compile_vec3(
                    c.get("half_dimensions"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                surface_only: c
                    .get("surface_only")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                direction: parse_direction(
                    c.get("direction"),
                    true,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_shape_disc") {
            EmitterShape::Disc {
                offset: compile_vec3(
                    c.get("offset"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                radius: compile_opt_val(
                    c.get("radius"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                plane_normal: compile_vec3(
                    c.get("plane_normal"),
                    [0.0, 1.0, 0.0],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                surface_only: c
                    .get("surface_only")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                direction: parse_direction(
                    c.get("direction"),
                    true,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_shape_sphere") {
            EmitterShape::Sphere {
                offset: compile_vec3(
                    c.get("offset"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                radius: compile_opt_val(
                    c.get("radius"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                surface_only: c
                    .get("surface_only")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                direction: parse_direction(
                    c.get("direction"),
                    true,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else if let Some(c) = comps.get("minecraft:emitter_shape_point") {
            EmitterShape::Point {
                offset: compile_vec3(
                    c.get("offset"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
                direction: parse_direction(
                    c.get("direction"),
                    false,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?,
            }
        } else {
            EmitterShape::Point {
                offset: [0.0; 3].map(MolangExpr::Const),
                direction: ShapeDirection::Vec([0.0; 3].map(MolangExpr::Const)),
            }
        };

        // Particle lifetime & block expiry
        let (max_lifetime, particle_expiration_expr) =
            if let Some(c) = comps.get("minecraft:particle_lifetime_expression") {
                let max_l = compile_opt_val(
                    c.get("max_lifetime"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let exp = if c.get("expiration_expression").is_some() {
                    Some(compile_opt_val(
                        c.get("expiration_expression"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                (max_l, exp)
            } else {
                (MolangExpr::Const(1.0), None)
            };

        let mut particle_creation_events = Vec::new();
        let mut particle_expiration_events = Vec::new();
        if let Some(c) = comps.get("minecraft:particle_lifetime_events") {
            particle_creation_events = parse_one_or_many_strings(c.get("creation_event"));
            particle_expiration_events = parse_one_or_many_strings(c.get("expiration_event"));
        }

        let parse_block_list = |key: &str| -> Vec<String> {
            comps
                .get(key)
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|b| {
                            b.as_str().map(|s| {
                                if s.contains(':') {
                                    s.to_owned()
                                } else {
                                    format!("minecraft:{s}")
                                }
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let expire_if_in_blocks = parse_block_list("minecraft:particle_expire_if_in_blocks");
        let expire_if_not_in_blocks =
            parse_block_list("minecraft:particle_expire_if_not_in_blocks");

        // Initial speed
        let (initial_speed, initial_speed_is_scalar) = if let Some(v) =
            comps.get("minecraft:particle_initial_speed")
        {
            if v.is_array() {
                (
                    compile_vec3(Some(v), [0.0; 3], &curve_names, &mut uses_emitter_scale_var)?,
                    false,
                )
            } else {
                let s = compile_opt_val(Some(v), 0.0, &curve_names, &mut uses_emitter_scale_var)?;
                ([s, MolangExpr::Const(0.0), MolangExpr::Const(0.0)], true)
            }
        } else {
            (
                [
                    MolangExpr::Const(0.0),
                    MolangExpr::Const(0.0),
                    MolangExpr::Const(0.0),
                ],
                true,
            )
        };

        // Initial spin
        let (initial_rotation, initial_rotation_rate) =
            if let Some(c) = comps.get("minecraft:particle_initial_spin") {
                let r = if c.get("rotation").is_some() {
                    Some(compile_opt_val(
                        c.get("rotation"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                let rr = if c.get("rotation_rate").is_some() {
                    Some(compile_opt_val(
                        c.get("rotation_rate"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                (r, rr)
            } else {
                (None, None)
            };

        // Dynamic motion
        let (linear_acceleration, linear_drag, rotation_acceleration, rotation_drag) =
            if let Some(c) = comps.get("minecraft:particle_motion_dynamic") {
                let accel = compile_vec3(
                    c.get("linear_acceleration"),
                    [0.0; 3],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let drag = compile_opt_val(
                    c.get("linear_drag_coefficient"),
                    0.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let rot_acc = if c.get("rotation_acceleration").is_some() {
                    Some(compile_opt_val(
                        c.get("rotation_acceleration"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                let rot_drag = if c.get("rotation_drag_coefficient").is_some() {
                    Some(compile_opt_val(
                        c.get("rotation_drag_coefficient"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                (accel, drag, rot_acc, rot_drag)
            } else {
                (
                    [0.0; 3].map(MolangExpr::Const),
                    MolangExpr::Const(0.0),
                    None,
                    None,
                )
            };

        // Parametric motion
        let (parametric_rotation, parametric_relative_position, parametric_direction) =
            if let Some(c) = comps.get("minecraft:particle_motion_parametric") {
                let rot = if c.get("rotation").is_some() {
                    Some(compile_opt_val(
                        c.get("rotation"),
                        0.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                let rel = if c.get("relative_position").is_some() {
                    Some(compile_vec3(
                        c.get("relative_position"),
                        [0.0; 3],
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                let dir = if c.get("direction").is_some() {
                    Some(compile_vec3(
                        c.get("direction"),
                        [0.0; 3],
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?)
                } else {
                    None
                };
                (rot, rel, dir)
            } else {
                (None, None, None)
            };

        // Collision
        let collision = if let Some(c) = comps.get("minecraft:particle_motion_collision") {
            let events_vec = c
                .get("events")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|ev| {
                            let name = ev.get("event")?.as_str()?.to_owned();
                            let min_speed =
                                ev.get("min_speed").and_then(|m| m.as_f64()).unwrap_or(0.0) as f32;
                            Some((name, min_speed))
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(CollisionConfig {
                collision_drag: c
                    .get("collision_drag")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32,
                restitution: c
                    .get("coefficient_of_restitution")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32,
                radius: c
                    .get("collision_radius")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.05) as f32,
                expire_on_contact: c
                    .get("expire_on_contact")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
                events: events_vec,
            })
        } else {
            None
        };

        // Billboard
        let billboard = comps
            .get("minecraft:particle_appearance_billboard")
            .ok_or("missing 'minecraft:particle_appearance_billboard'")?;
        let size = compile_vec2(
            billboard.get("size"),
            [0.1, 0.1],
            &curve_names,
            &mut uses_emitter_scale_var,
        )?;
        let facing_camera_mode = billboard
            .get("facing_camera_mode")
            .and_then(|v| v.as_str())
            .unwrap_or("rotate_xyz")
            .to_owned();

        let uv = if let Some(uv_val) = billboard.get("uv") {
            let tw = uv_val
                .get("texture_width")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .max(1.0) as f32;
            let th = uv_val
                .get("texture_height")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
                .max(1.0) as f32;
            if let Some(fb) = uv_val.get("flipbook") {
                let base_uv = compile_vec2(
                    fb.get("base_UV"),
                    [0.0, 0.0],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let size_uv_expr = compile_vec2(
                    fb.get("size_UV"),
                    [tw, th],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let step_uv_expr = compile_vec2(
                    fb.get("step_UV"),
                    [0.0, 0.0],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let size_uv = [
                    match size_uv_expr[0] {
                        MolangExpr::Const(v) => v,
                        _ => tw,
                    },
                    match size_uv_expr[1] {
                        MolangExpr::Const(v) => v,
                        _ => th,
                    },
                ];
                let step_uv = [
                    match step_uv_expr[0] {
                        MolangExpr::Const(v) => v,
                        _ => 0.0,
                    },
                    match step_uv_expr[1] {
                        MolangExpr::Const(v) => v,
                        _ => 0.0,
                    },
                ];
                let frames_per_second = fb
                    .get("frames_per_second")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0) as f32;
                let max_frame = compile_opt_val(
                    fb.get("max_frame"),
                    1.0,
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let stretch_to_lifetime = fb
                    .get("stretch_to_lifetime")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let looping = fb.get("loop").and_then(|v| v.as_bool()).unwrap_or(false);
                UvConfig::Flipbook {
                    texture_width: tw,
                    texture_height: th,
                    flipbook: FlipbookConfig {
                        base_uv,
                        size_uv,
                        step_uv,
                        frames_per_second,
                        max_frame,
                        stretch_to_lifetime,
                        looping,
                    },
                }
            } else {
                let uv_origin = compile_vec2(
                    uv_val.get("uv"),
                    [0.0, 0.0],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                let uv_size = compile_vec2(
                    uv_val.get("uv_size"),
                    [tw, th],
                    &curve_names,
                    &mut uses_emitter_scale_var,
                )?;
                UvConfig::Static {
                    texture_width: tw,
                    texture_height: th,
                    uv: uv_origin,
                    uv_size,
                }
            }
        } else {
            UvConfig::Full
        };

        // Tinting
        let tint = if let Some(c) = comps.get("minecraft:particle_appearance_tinting") {
            match c.get("color") {
                Some(serde_json::Value::Array(arr)) if arr.len() == 4 => TintConfig::Static([
                    compile_opt_val(
                        Some(&arr[0]),
                        1.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?,
                    compile_opt_val(
                        Some(&arr[1]),
                        1.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?,
                    compile_opt_val(
                        Some(&arr[2]),
                        1.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?,
                    compile_opt_val(
                        Some(&arr[3]),
                        1.0,
                        &curve_names,
                        &mut uses_emitter_scale_var,
                    )?,
                ]),
                Some(serde_json::Value::Object(obj)) => {
                    let interpolant = if obj.get("interpolant").is_some() {
                        Some(compile_opt_val(
                            obj.get("interpolant"),
                            0.0,
                            &curve_names,
                            &mut uses_emitter_scale_var,
                        )?)
                    } else {
                        None
                    };
                    let mut stops = Vec::new();
                    match obj.get("gradient") {
                        Some(serde_json::Value::Object(grad)) => {
                            for (k, v) in grad {
                                let t: f32 = k
                                    .parse()
                                    .map_err(|_| format!("invalid tint gradient stop '{k}'"))?;
                                let hex = v
                                    .as_str()
                                    .ok_or_else(|| format!("gradient stop '{k}' not string"))?;
                                stops.push(ColorStop {
                                    t,
                                    rgba: parse_hex_color(hex)?,
                                });
                            }
                        }
                        Some(serde_json::Value::Array(arr)) => {
                            let n = arr.len().max(2) - 1;
                            for (i, v) in arr.iter().enumerate() {
                                if let Some(hex) = v.as_str() {
                                    stops.push(ColorStop {
                                        t: i as f32 / n as f32,
                                        rgba: parse_hex_color(hex)?,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                    if let Some(gradient) = ColorGradient::new(stops) {
                        TintConfig::Gradient {
                            interpolant,
                            gradient,
                        }
                    } else {
                        TintConfig::None
                    }
                }
                _ => TintConfig::None,
            }
        } else {
            TintConfig::None
        };

        let has_lighting = comps.contains_key("minecraft:particle_appearance_lighting");

        Ok(Self {
            identifier,
            material,
            raw_texture,
            texture,
            curves,
            events,
            emitter_rate,
            emitter_lifetime,
            emitter_creation_events,
            emitter_expiration_events,
            local_position,
            local_rotation,
            emitter_shape,
            max_lifetime,
            particle_expiration_expr,
            particle_creation_events,
            particle_expiration_events,
            expire_if_in_blocks,
            expire_if_not_in_blocks,
            initial_speed,
            initial_speed_is_scalar,
            initial_rotation,
            initial_rotation_rate,
            linear_acceleration,
            linear_drag,
            rotation_acceleration,
            rotation_drag,
            parametric_rotation,
            parametric_relative_position,
            parametric_direction,
            collision,
            size,
            facing_camera_mode,
            uv,
            tint,
            has_lighting,
            uses_emitter_scale_var,
        })
    }
}

// ============================================================================
// Registry
// ============================================================================

#[derive(Default)]
pub struct BedrockParticleRegistry {
    defs: FxHashMap<String, Arc<BedrockParticleDef>>,
}

impl BedrockParticleRegistry {
    pub fn load(root: &ResourceSource) -> Self {
        let mut defs = FxHashMap::default();
        for ns in root.namespaces("assets") {
            let prefix = format!("assets/{ns}/particles/");
            for path in root.list(&prefix) {
                if !path.ends_with(".particle.json") {
                    continue;
                }
                let Ok(bytes) = root.read(&path) else {
                    continue;
                };
                match BedrockParticleDef::parse_slice(&bytes) {
                    Ok(def) => {
                        defs.insert(def.identifier.clone(), Arc::new(def));
                    }
                    Err(err) => {
                        log::warn!("failed to parse Bedrock particle {path}: {err}");
                    }
                }
            }
        }
        Self { defs }
    }

    pub fn get(&self, id: &str) -> Option<&Arc<BedrockParticleDef>> {
        self.defs.get(id)
    }

    pub fn insert(&mut self, def: BedrockParticleDef) {
        self.defs.insert(def.identifier.clone(), Arc::new(def));
    }

    pub fn len(&self) -> usize {
        self.defs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.defs.keys().map(String::as_str)
    }
}

// ============================================================================
// Runtime Emitter & Particle State
// ============================================================================

#[derive(Clone, Debug)]
pub struct BedrockParticleState {
    def: Arc<BedrockParticleDef>,
    _emitter_token: Arc<()>,
    particle_random: [f32; 4],
    emitter_random: [f32; 4],
    emitter_age_at_spawn: f32,
    emitter_lifetime: f32,
    emitter_scale: f32,
    emitter_rotation: Quat,
    base_position: [f64; 3],
    dig_uv: [f32; 4],
    vel_bps: [f32; 3],
    rot_deg: f32,
    rot_rate_deg: f32,
    static_uv_base: [f32; 2],
    max_life_sec: f32,
    size_scale: f32,
    expired_events_fired: bool,
}

#[derive(Clone)]
pub struct BedrockEmitterInstance {
    pub def: Arc<BedrockParticleDef>,
    pub position: [f64; 3],
    pub rotation: Quat,
    pub scale: f32,
    pub dig_uv: [f32; 4],
    pub terrain_sprite: Option<String>,
    pub age_ticks: u32,
    pub emitter_lifetime: f32,
    pub emitter_random: [f32; 4],
    pub accumulator: f32,
    pub instant_emitted: bool,
    pub creation_fired: bool,
    pub expiration_fired: bool,
    pub removed: bool,
    pub token: Arc<()>,
    random: LegacyRandom,
}

impl BedrockEmitterInstance {
    pub fn new(
        def: Arc<BedrockParticleDef>,
        position: [f64; 3],
        rotation: Quat,
        scale: f32,
        seed: i64,
    ) -> Self {
        let mut random = LegacyRandom::new(seed);
        let emitter_random = [
            random.next_float(),
            random.next_float(),
            random.next_float(),
            random.next_float(),
        ];
        let mut ctx = MolangContext {
            particle_age: 0.0,
            particle_lifetime: 1.0,
            particle_random: emitter_random,
            emitter_age: 0.0,
            emitter_lifetime: 1.0,
            emitter_random,
            emitter_scale: scale,
            dig_uv: [0.0, 0.0, 1.0, 1.0],
            curves: &def.curves,
            random: &mut random,
        };
        let emitter_lifetime = match &def.emitter_lifetime {
            EmitterLifetime::Once { active_time } => active_time.eval(&mut ctx).max(DT),
            EmitterLifetime::Looping { active_time, .. } => active_time.eval(&mut ctx).max(DT),
            EmitterLifetime::Expression { .. } => 1.0,
        };
        Self {
            def,
            position,
            rotation,
            scale,
            dig_uv: [0.0, 0.0, 1.0, 1.0],
            terrain_sprite: None,
            age_ticks: 0,
            emitter_lifetime,
            emitter_random,
            accumulator: 0.0,
            instant_emitted: false,
            creation_fired: false,
            expiration_fired: false,
            removed: false,
            token: Arc::new(()),
            random,
        }
    }

    pub fn live_particles(&self) -> usize {
        Arc::strong_count(&self.token).saturating_sub(1)
    }
}

fn eval_vec3(exprs: &[MolangExpr; 3], ctx: &mut MolangContext<'_>) -> [f32; 3] {
    [exprs[0].eval(ctx), exprs[1].eval(ctx), exprs[2].eval(ctx)]
}

fn sample_emitter_shape(
    def: &BedrockParticleDef,
    ctx: &mut MolangContext<'_>,
    emitter_pos: [f64; 3],
    emitter_rot: Quat,
    shape_scale: f32,
) -> ([f64; 3], [f32; 3]) {
    let (local_offset, local_dir) = match &def.emitter_shape {
        EmitterShape::Point { offset, direction } => {
            let off = eval_vec3(offset, ctx);
            let dir = match direction {
                ShapeDirection::Outwards => [0.0, 1.0, 0.0],
                ShapeDirection::Inwards => [0.0, -1.0, 0.0],
                ShapeDirection::Vec(v) => eval_vec3(v, ctx),
            };
            (off, dir)
        }
        EmitterShape::Box {
            offset,
            half_dimensions,
            surface_only,
            direction,
        } => {
            let off = eval_vec3(offset, ctx);
            let half = eval_vec3(half_dimensions, ctx);
            let mut rel = [
                (ctx.random.next_float() * 2.0 - 1.0) * half[0],
                (ctx.random.next_float() * 2.0 - 1.0) * half[1],
                (ctx.random.next_float() * 2.0 - 1.0) * half[2],
            ];
            if *surface_only {
                let face = (ctx.random.next_float() * 3.0) as usize % 3;
                let sign = if ctx.random.next_float() < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                rel[face] = sign * half[face];
            }
            let pos = [off[0] + rel[0], off[1] + rel[1], off[2] + rel[2]];
            let dir = match direction {
                ShapeDirection::Outwards => FVec3::from_array(rel).normalize_or_zero().to_array(),
                ShapeDirection::Inwards => (-FVec3::from_array(rel)).normalize_or_zero().to_array(),
                ShapeDirection::Vec(v) => eval_vec3(v, ctx),
            };
            (pos, dir)
        }
        EmitterShape::Disc {
            offset,
            radius,
            plane_normal,
            surface_only,
            direction,
        } => {
            let off = eval_vec3(offset, ctx);
            let rad = radius.eval(ctx).abs();
            let normal = FVec3::from_array(eval_vec3(plane_normal, ctx)).normalize_or(FVec3::Y);
            let up_ref = if normal.y.abs() < 0.999 {
                FVec3::Y
            } else {
                FVec3::X
            };
            let t1 = up_ref.cross(normal).normalize_or(FVec3::X);
            let t2 = normal.cross(t1).normalize_or(FVec3::Z);
            let angle = ctx.random.next_float() * std::f32::consts::TAU;
            let r = if *surface_only {
                rad
            } else {
                rad * ctx.random.next_float().sqrt()
            };
            let rel_v = (t1 * angle.cos() + t2 * angle.sin()) * r;
            let rel = rel_v.to_array();
            let pos = [off[0] + rel[0], off[1] + rel[1], off[2] + rel[2]];
            let dir = match direction {
                ShapeDirection::Outwards => rel_v.normalize_or_zero().to_array(),
                ShapeDirection::Inwards => (-rel_v).normalize_or_zero().to_array(),
                ShapeDirection::Vec(v) => eval_vec3(v, ctx),
            };
            (pos, dir)
        }
        EmitterShape::Sphere {
            offset,
            radius,
            surface_only,
            direction,
        } => {
            let off = eval_vec3(offset, ctx);
            let rad = radius.eval(ctx).abs();
            let theta = ctx.random.next_float() * std::f32::consts::TAU;
            let cos_phi = ctx.random.next_float() * 2.0 - 1.0;
            let sin_phi = (1.0 - cos_phi * cos_phi).max(0.0).sqrt();
            let unit = FVec3::new(sin_phi * theta.cos(), cos_phi, sin_phi * theta.sin());
            let r = if *surface_only {
                rad
            } else {
                rad * ctx.random.next_float().cbrt()
            };
            let rel_v = unit * r;
            let rel = rel_v.to_array();
            let pos = [off[0] + rel[0], off[1] + rel[1], off[2] + rel[2]];
            let dir = match direction {
                ShapeDirection::Outwards => unit.to_array(),
                ShapeDirection::Inwards => (-unit).to_array(),
                ShapeDirection::Vec(v) => eval_vec3(v, ctx),
            };
            (pos, dir)
        }
    };

    let rot = if def.local_rotation {
        emitter_rot
    } else {
        Quat::IDENTITY
    };
    let rotated_off = rot * (FVec3::from_array(local_offset) * shape_scale);
    let rotated_dir = rot * FVec3::from_array(local_dir);
    let world_pos = [
        emitter_pos[0] + f64::from(rotated_off.x),
        emitter_pos[1] + f64::from(rotated_off.y),
        emitter_pos[2] + f64::from(rotated_off.z),
    ];
    (world_pos, rotated_dir.to_array())
}

fn map_facing_mode(def: &BedrockParticleDef, emitter_rot: Quat) -> ParticleOrientation {
    match def.facing_camera_mode.as_str() {
        "rotate_xyz" => ParticleOrientation::RotateXyz,
        "lookat_xyz" => ParticleOrientation::LookAtXyz,
        "lookat_y" => ParticleOrientation::LookAtY,
        "rotate_y" => ParticleOrientation::RotateY,
        "lookat_direction" => ParticleOrientation::LookAtDirection,
        "direction_z" => ParticleOrientation::DirectionZ,
        "emitter_transform_xz" => {
            let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
            if def.local_rotation && emitter_rot != Quat::IDENTITY {
                ParticleOrientation::Custom(emitter_rot * flat)
            } else {
                ParticleOrientation::Flat
            }
        }
        "emitter_transform_xy" => {
            if def.local_rotation && emitter_rot != Quat::IDENTITY {
                ParticleOrientation::Custom(emitter_rot)
            } else {
                ParticleOrientation::Fixed
            }
        }
        _ => ParticleOrientation::RotateXyz,
    }
}

fn compute_uv(
    uv: &UvConfig,
    ctx: &mut MolangContext<'_>,
    static_base: [f32; 2],
    age_sec: f32,
    max_life_sec: f32,
) -> [f32; 4] {
    match uv {
        UvConfig::Full => [0.0, 0.0, 1.0, 1.0],
        UvConfig::Static {
            texture_width,
            texture_height,
            uv,
            uv_size,
        } => {
            let u = uv[0].eval(ctx);
            let v = uv[1].eval(ctx);
            let uw = uv_size[0].eval(ctx);
            let vh = uv_size[1].eval(ctx);
            [
                u / *texture_width,
                v / *texture_height,
                (u + uw) / *texture_width,
                (v + vh) / *texture_height,
            ]
        }
        UvConfig::Flipbook {
            texture_width,
            texture_height,
            flipbook,
        } => {
            let max_frame = (flipbook.max_frame.eval(ctx).round().max(1.0)) as usize;
            let frame = if flipbook.stretch_to_lifetime {
                let frac = (age_sec / max_life_sec.max(DT)).clamp(0.0, 1.0);
                ((frac * max_frame as f32).floor() as usize).min(max_frame - 1)
            } else if flipbook.frames_per_second > 0.0 {
                let raw = (age_sec * flipbook.frames_per_second).floor().max(0.0) as usize;
                if flipbook.looping {
                    raw % max_frame
                } else {
                    raw.min(max_frame - 1)
                }
            } else {
                0
            };
            let px = (static_base[0] + flipbook.step_uv[0] * frame as f32)
                .clamp(0.0, (*texture_width - flipbook.size_uv[0]).max(0.0));
            let py = (static_base[1] + flipbook.step_uv[1] * frame as f32)
                .clamp(0.0, (*texture_height - flipbook.size_uv[1]).max(0.0));
            [
                px / *texture_width,
                py / *texture_height,
                (px + flipbook.size_uv[0]) / *texture_width,
                (py + flipbook.size_uv[1]) / *texture_height,
            ]
        }
    }
}

fn eval_tint(tint: &TintConfig, ctx: &mut MolangContext<'_>) -> [f32; 4] {
    match tint {
        TintConfig::None => [1.0; 4],
        TintConfig::Static(arr) => [
            arr[0].eval(ctx).clamp(0.0, 1.0),
            arr[1].eval(ctx).clamp(0.0, 1.0),
            arr[2].eval(ctx).clamp(0.0, 1.0),
            arr[3].eval(ctx).clamp(0.0, 1.0),
        ],
        TintConfig::Gradient {
            interpolant,
            gradient,
        } => {
            let t = interpolant.as_ref().map_or(0.0, |e| e.eval(ctx));
            gradient.sample(t)
        }
    }
}

fn block_matches_list(list: &[String], level: &ParticleLevel<'_>, pos: [f64; 3]) -> bool {
    if list.is_empty() {
        return false;
    }
    let b = ParticleLevel::block_at(pos);
    let state = level.block(b[0], b[1], b[2]);
    if state == level.world.air {
        return list.iter().any(|name| name == "minecraft:air");
    }
    if let Some(sf) = level.facts.states.get(state.0 as usize) {
        if list.iter().any(|name| name == sf.name.as_ref()) {
            return true;
        }
        if sf.fluid == crate::blocks::Fluid::Water || sf.waterlogged {
            return list.iter().any(|name| name == "minecraft:water");
        }
        if sf.fluid == crate::blocks::Fluid::Lava {
            return list.iter().any(|name| name == "minecraft:lava");
        }
    }
    false
}

fn vanilla_event_type(effect: &str) -> Option<ParticleType> {
    if effect == "minecraft:rain_splash_particle" {
        return Some(ParticleType::Rain);
    }
    ParticleType::from_name(effect)
}

fn collect_bedrock_events(
    def: &BedrockParticleDef,
    event_names: &[String],
    pos: [f64; 3],
    rot: Quat,
    scale: f32,
    out: &mut Vec<(String, bool, [f64; 3], Quat, f32)>,
) {
    for ev_name in event_names {
        if let Some(effects) = def.events.get(ev_name) {
            for eff in effects {
                out.push((eff.effect.clone(), eff.is_emitter, pos, rot, scale));
            }
        }
    }
}

impl ParticleEngine {
    pub fn load_bedrock_particles(&mut self, root: &ResourceSource) {
        self.bedrock_registry = Arc::new(BedrockParticleRegistry::load(root));
    }

    pub fn bedrock_registry(&self) -> &BedrockParticleRegistry {
        &self.bedrock_registry
    }

    pub fn bedrock_emitter_count(&self) -> usize {
        self.bedrock_emitters.len()
    }

    /// Spawns a Bedrock `.particle.json` emitter by identifier (e.g. `"ec_ad:amber"`).
    /// Returns `true` if the identifier exists and was admitted; `false` on unknown ID or
    /// distance/setting rejection (never panics).
    pub fn spawn_bedrock_emitter(
        &mut self,
        id: &str,
        position: [f64; 3],
        rotation: Quat,
        scale: f32,
    ) -> bool {
        self.spawn_bedrock_emitter_with(id, position, rotation, scale, None, None)
    }

    pub fn spawn_bedrock_emitter_with(
        &mut self,
        id: &str,
        position: [f64; 3],
        rotation: Quat,
        scale: f32,
        dig_uv: Option<[f32; 4]>,
        terrain_sprite: Option<String>,
    ) -> bool {
        let Some(def) = self.bedrock_registry.get(id).cloned() else {
            return false;
        };
        let minimal = self.calculate_particle_level(false) == 2;
        let distance: f64 = position
            .iter()
            .zip(self.camera)
            .map(|(p, c)| (p - c).powi(2))
            .sum();
        if minimal || !distance.is_finite() || distance > 1024.0 {
            return false;
        }
        let seed = self.seeds.next_long();
        let mut inst = BedrockEmitterInstance::new(
            def,
            position,
            rotation,
            if scale.is_finite() && scale > 0.0 {
                scale
            } else {
                1.0
            },
            seed,
        );
        if let Some(uv) = dig_uv {
            inst.dig_uv = uv;
        }
        inst.terrain_sprite = terrain_sprite;
        self.bedrock_emitters.push(inst);
        true
    }

    pub(super) fn tick_bedrock_emitters(&mut self) {
        if self.bedrock_emitters.is_empty() {
            return;
        }
        let mut emitters = std::mem::take(&mut self.bedrock_emitters);
        let mut spawned_events: Vec<(String, bool, [f64; 3], Quat, f32)> = Vec::new();
        for emitter in &mut emitters {
            let def = emitter.def.clone();
            if !emitter.creation_fired {
                emitter.creation_fired = true;
                collect_bedrock_events(
                    &def,
                    &def.emitter_creation_events,
                    emitter.position,
                    emitter.rotation,
                    emitter.scale,
                    &mut spawned_events,
                );
            }

            let live = emitter.live_particles();
            let emitter_age = emitter.age_ticks as f32 * DT;
            let mut eval_ctx = MolangContext {
                particle_age: 0.0,
                particle_lifetime: 1.0,
                particle_random: emitter.emitter_random,
                emitter_age,
                emitter_lifetime: emitter.emitter_lifetime,
                emitter_random: emitter.emitter_random,
                emitter_scale: emitter.scale,
                dig_uv: emitter.dig_uv,
                curves: &def.curves,
                random: &mut emitter.random,
            };

            let mut expr_expired = false;
            let active = match &def.emitter_lifetime {
                EmitterLifetime::Once { .. } => {
                    emitter.age_ticks == 0 || emitter_age < emitter.emitter_lifetime
                }
                EmitterLifetime::Looping {
                    active_time,
                    sleep_time,
                } => {
                    let a = active_time.eval(&mut eval_ctx).max(DT);
                    let s = sleep_time.eval(&mut eval_ctx).max(0.0);
                    let period = a + s;
                    if period > 0.0 {
                        (emitter_age % period) < a
                    } else {
                        true
                    }
                }
                EmitterLifetime::Expression {
                    activation,
                    expiration,
                } => {
                    let act = activation.eval(&mut eval_ctx) != 0.0;
                    expr_expired = expiration.eval(&mut eval_ctx) != 0.0;
                    if emitter.age_ticks == 0 {
                        act
                    } else {
                        act && !expr_expired
                    }
                }
            };

            let mut to_emit = 0usize;
            if active {
                match &def.emitter_rate {
                    EmitterRate::Instant { num_particles } => {
                        if !emitter.instant_emitted {
                            emitter.instant_emitted = true;
                            let raw = num_particles.eval(&mut eval_ctx);
                            to_emit = if raw.is_nan() {
                                0
                            } else {
                                (raw.round().max(0.0) as usize).min(MAX_PARTICLES)
                            };
                        }
                    }
                    EmitterRate::Steady {
                        spawn_rate,
                        max_particles,
                    } => {
                        let rate = spawn_rate.eval(&mut eval_ctx).max(0.0);
                        let raw_max = max_particles.eval(&mut eval_ctx);
                        let max_p = if raw_max.is_nan() {
                            0
                        } else {
                            (raw_max.round().max(0.0) as usize).min(MAX_PARTICLES)
                        };
                        if live < max_p {
                            emitter.accumulator += rate * DT;
                            let want = emitter.accumulator.floor() as usize;
                            emitter.accumulator -= want as f32;
                            to_emit = want.min(max_p - live);
                        }
                    }
                    EmitterRate::Manual { .. } => {}
                }
            }

            let finished = match &def.emitter_lifetime {
                EmitterLifetime::Once { .. } => emitter_age >= emitter.emitter_lifetime,
                EmitterLifetime::Looping { .. } => false,
                EmitterLifetime::Expression { .. } => expr_expired,
            };

            for _ in 0..to_emit {
                let p = self.build_bedrock_particle(emitter);
                if !def.particle_creation_events.is_empty() {
                    collect_bedrock_events(
                        &def,
                        &def.particle_creation_events,
                        p.position,
                        emitter.rotation,
                        emitter.scale,
                        &mut spawned_events,
                    );
                }
                self.push(p);
            }

            emitter.age_ticks += 1;
            if finished {
                emitter.removed = true;
                if !emitter.expiration_fired {
                    emitter.expiration_fired = true;
                    collect_bedrock_events(
                        &def,
                        &def.emitter_expiration_events,
                        emitter.position,
                        emitter.rotation,
                        emitter.scale,
                        &mut spawned_events,
                    );
                }
            }
        }
        emitters.retain(|e| !e.removed);
        self.bedrock_emitters = emitters;

        for (effect, is_emitter, pos, rot, scale) in spawned_events {
            self.trigger_bedrock_effect(&effect, is_emitter, pos, rot, scale);
        }
    }

    fn resolve_bedrock_sprite_name(&self, emitter: &BedrockEmitterInstance) -> String {
        match &emitter.def.texture {
            BedrockTexture::Sprite(name) => name.clone(),
            BedrockTexture::AstemirLibParticles => {
                if self.atlas.contains_key("astemirlib_re:emitter/particles") {
                    "astemirlib_re:emitter/particles".to_owned()
                } else if self.atlas.contains_key("particle/particles") {
                    "particle/particles".to_owned()
                } else {
                    "astemirlib_re:emitter/particles".to_owned()
                }
            }
            BedrockTexture::Terrain => {
                if let Some(sprite) = &emitter.terrain_sprite {
                    sprite.clone()
                } else if self.atlas.contains_key("block/stone") {
                    "block/stone".to_owned()
                } else {
                    "block/dirt".to_owned()
                }
            }
        }
    }

    fn build_bedrock_particle(&mut self, emitter: &mut BedrockEmitterInstance) -> Particle {
        let def = emitter.def.clone();
        let seed = self.seeds.next_long();
        let mut p_rand = LegacyRandom::new(seed);
        let particle_random = [
            p_rand.next_float(),
            p_rand.next_float(),
            p_rand.next_float(),
            p_rand.next_float(),
        ];
        let emitter_age = emitter.age_ticks as f32 * DT;
        let shape_scale = if def.uses_emitter_scale_var {
            1.0
        } else {
            emitter.scale
        };
        let size_scale = if def.uses_emitter_scale_var {
            1.0
        } else {
            emitter.scale
        };

        let mut ctx = MolangContext {
            particle_age: 0.0,
            particle_lifetime: 1.0,
            particle_random,
            emitter_age,
            emitter_lifetime: emitter.emitter_lifetime,
            emitter_random: emitter.emitter_random,
            emitter_scale: emitter.scale,
            dig_uv: emitter.dig_uv,
            curves: &def.curves,
            random: &mut p_rand,
        };

        let (world_pos, dir) = sample_emitter_shape(
            &def,
            &mut ctx,
            emitter.position,
            emitter.rotation,
            shape_scale,
        );
        let max_life_sec = def.max_lifetime.eval(&mut ctx).max(DT);
        ctx.particle_lifetime = max_life_sec;

        let vel_bps = if def.initial_speed_is_scalar {
            let speed = def.initial_speed[0].eval(&mut ctx);
            let d = FVec3::from_array(dir).normalize_or_zero() * speed;
            d.to_array()
        } else {
            eval_vec3(&def.initial_speed, &mut ctx)
        };

        let rot_deg = def
            .initial_rotation
            .as_ref()
            .map_or(0.0, |e| e.eval(&mut ctx));
        let rot_rate_deg = def
            .initial_rotation_rate
            .as_ref()
            .map_or(0.0, |e| e.eval(&mut ctx));

        let static_uv_base = match &def.uv {
            UvConfig::Flipbook { flipbook, .. } => [
                flipbook.base_uv[0].eval(&mut ctx),
                flipbook.base_uv[1].eval(&mut ctx),
            ],
            _ => [0.0, 0.0],
        };

        let size_xy = [
            (def.size[0].eval(&mut ctx) * size_scale).max(0.0),
            (def.size[1].eval(&mut ctx) * size_scale).max(0.0),
        ];
        let rgba = eval_tint(&def.tint, &mut ctx);
        let uv = compute_uv(&def.uv, &mut ctx, static_uv_base, 0.0, max_life_sec);

        let sprite_name = self.resolve_bedrock_sprite_name(emitter);
        let mut p = Particle::blank(ParticleType::Smoke, world_pos);
        p.sprite = Sprite::Named(sprite_name);
        p.lifetime = (max_life_sec * 20.0).round().max(1.0) as i32;
        if let Some(dir_exprs) = &def.parametric_direction {
            let d = eval_vec3(dir_exprs, &mut ctx);
            let rotated = if def.local_rotation {
                emitter.rotation * FVec3::from_array(d)
            } else {
                FVec3::from_array(d)
            };
            p.velocity = [
                f64::from(rotated.x),
                f64::from(rotated.y),
                f64::from(rotated.z),
            ];
        } else {
            p.velocity = [
                f64::from(vel_bps[0]) * DT_F64,
                f64::from(vel_bps[1]) * DT_F64,
                f64::from(vel_bps[2]) * DT_F64,
            ];
        }
        p.random = p_rand;
        p.size = size_xy[0].max(size_xy[1]);
        p.size_xy = Some(size_xy);
        p.rgba = rgba;
        p.uv = uv;
        p.roll = rot_deg.to_radians();
        p.o_roll = p.roll;
        p.orientation = map_facing_mode(&def, emitter.rotation);
        p.blend_mode = def.material.to_blend_mode();
        p.additive = def.material == BedrockMaterial::Add;
        p.light = if def.has_lighting {
            Light::World
        } else {
            Light::FullBright
        };
        if let Some(col) = &def.collision {
            let d = (col.radius * 2.0).max(0.02);
            p.set_size(d, d);
            p.has_physics = true;
        } else {
            p.has_physics = false;
        }
        p.behaviour = super::particles::Behaviour::Bedrock;
        p.bedrock = Some(Box::new(BedrockParticleState {
            def,
            _emitter_token: emitter.token.clone(),
            particle_random,
            emitter_random: emitter.emitter_random,
            emitter_age_at_spawn: emitter_age,
            emitter_lifetime: emitter.emitter_lifetime,
            emitter_scale: emitter.scale,
            emitter_rotation: emitter.rotation,
            base_position: world_pos,
            dig_uv: emitter.dig_uv,
            vel_bps,
            rot_deg,
            rot_rate_deg,
            static_uv_base,
            max_life_sec,
            size_scale,
            expired_events_fired: false,
        }));
        p
    }

    fn trigger_bedrock_effect(
        &mut self,
        effect: &str,
        is_emitter: bool,
        position: [f64; 3],
        rotation: Quat,
        scale: f32,
    ) {
        self.trigger_bedrock_effect_depth(effect, is_emitter, position, rotation, scale, 0);
    }

    fn trigger_bedrock_effect_depth(
        &mut self,
        effect: &str,
        is_emitter: bool,
        position: [f64; 3],
        rotation: Quat,
        scale: f32,
        depth: u8,
    ) {
        if depth >= 8 {
            return;
        }
        if let Some(def) = self.bedrock_registry.get(effect).cloned() {
            let is_manual = matches!(def.emitter_rate, EmitterRate::Manual { .. });
            if is_emitter && !is_manual {
                self.spawn_bedrock_emitter(effect, position, rotation, scale);
            } else {
                let seed = self.seeds.next_long();
                let mut tmp =
                    BedrockEmitterInstance::new(def.clone(), position, rotation, scale, seed);
                let p = self.build_bedrock_particle(&mut tmp);
                let p_pos = p.position;
                self.push(p);
                if !def.particle_creation_events.is_empty() {
                    let mut creation_events = Vec::new();
                    collect_bedrock_events(
                        &def,
                        &def.particle_creation_events,
                        p_pos,
                        rotation,
                        scale,
                        &mut creation_events,
                    );
                    for (ev_effect, ev_is_emitter, ev_pos, ev_rot, ev_scale) in creation_events {
                        self.trigger_bedrock_effect_depth(
                            &ev_effect,
                            ev_is_emitter,
                            ev_pos,
                            ev_rot,
                            ev_scale,
                            depth + 1,
                        );
                    }
                }
            }
            return;
        }
        if let Some(ty) = vanilla_event_type(effect) {
            self.add(&ParticleOptions::simple(ty), position, [0.0; 3]);
        }
    }

    pub(super) fn tick_bedrock_particle(&mut self, p: &mut Particle, level: &ParticleLevel<'_>) {
        let Some(mut state) = p.bedrock.take() else {
            p.remove();
            return;
        };
        let def = state.def.clone();
        if !p.advance_age() {
            if !state.expired_events_fired {
                state.expired_events_fired = true;
                let events = def.particle_expiration_events.clone();
                let ev_map = &def.events;
                let pos = p.position;
                let rot = state.emitter_rotation;
                let scale = state.emitter_scale;
                let mut queued: Vec<(String, bool)> = Vec::new();
                for ev_name in &events {
                    if let Some(effects) = ev_map.get(ev_name) {
                        for eff in effects {
                            queued.push((eff.effect.clone(), eff.is_emitter));
                        }
                    }
                }
                for (effect, is_emitter) in queued {
                    self.trigger_bedrock_effect(&effect, is_emitter, pos, rot, scale);
                }
            }
            return;
        }

        let age_sec = p.age as f32 * DT;
        let mut p_rand = std::mem::replace(&mut p.random, LegacyRandom::new(0));
        let mut ctx = MolangContext {
            particle_age: age_sec,
            particle_lifetime: state.max_life_sec,
            particle_random: state.particle_random,
            emitter_age: state.emitter_age_at_spawn + age_sec,
            emitter_lifetime: state.emitter_lifetime,
            emitter_random: state.emitter_random,
            emitter_scale: state.emitter_scale,
            dig_uv: state.dig_uv,
            curves: &def.curves,
            random: &mut p_rand,
        };

        // Block-in / not-in expiry
        let expire_block = (!def.expire_if_in_blocks.is_empty()
            && block_matches_list(&def.expire_if_in_blocks, level, p.position))
            || (!def.expire_if_not_in_blocks.is_empty()
                && !block_matches_list(&def.expire_if_not_in_blocks, level, p.position));
        let expire_expr = def
            .particle_expiration_expr
            .as_ref()
            .is_some_and(|e| e.eval(&mut ctx) != 0.0);
        if expire_block || expire_expr {
            p.random = p_rand;
            p.remove();
            if !state.expired_events_fired {
                state.expired_events_fired = true;
                let mut queued: Vec<(String, bool)> = Vec::new();
                for ev_name in &def.particle_expiration_events {
                    if let Some(effects) = def.events.get(ev_name) {
                        for eff in effects {
                            queued.push((eff.effect.clone(), eff.is_emitter));
                        }
                    }
                }
                for (effect, is_emitter) in queued {
                    self.trigger_bedrock_effect(
                        &effect,
                        is_emitter,
                        p.position,
                        state.emitter_rotation,
                        state.emitter_scale,
                    );
                }
            }
            p.bedrock = Some(state);
            return;
        }

        // Dynamic motion
        let accel = eval_vec3(&def.linear_acceleration, &mut ctx);
        let drag = def.linear_drag.eval(&mut ctx).max(0.0);
        if drag > 1.0e-4 {
            let e = (-drag * DT).exp();
            for i in 0..3 {
                state.vel_bps[i] = state.vel_bps[i] * e + (accel[i] / drag) * (1.0 - e);
            }
        } else {
            for i in 0..3 {
                state.vel_bps[i] += accel[i] * DT;
            }
        }

        let mut collision_events: Vec<(String, bool)> = Vec::new();
        let mut expired_by_collision = false;

        if let Some(rel_exprs) = &def.parametric_relative_position {
            let rel = eval_vec3(rel_exprs, &mut ctx);
            p.set_pos([
                state.base_position[0] + f64::from(rel[0]),
                state.base_position[1] + f64::from(rel[1]),
                state.base_position[2] + f64::from(rel[2]),
            ]);
        } else {
            let d = [
                f64::from(state.vel_bps[0]) * DT_F64,
                f64::from(state.vel_bps[1]) * DT_F64,
                f64::from(state.vel_bps[2]) * DT_F64,
            ];
            if let Some(col) = &def.collision {
                let moved = level.collide_box(p.bb, d);
                let hit = [
                    (moved[0] - d[0]).abs() > 1.0e-6,
                    (moved[1] - d[1]).abs() > 1.0e-6,
                    (moved[2] - d[2]).abs() > 1.0e-6,
                ];
                if moved != [0.0; 3] {
                    p.bb = p.bb.move_by(horizon_core::geometry::Vec3::new(
                        moved[0], moved[1], moved[2],
                    ));
                    p.set_location_from_bb();
                }
                p.on_ground = hit[1] && d[1] < 0.0;
                if hit[0] || hit[1] || hit[2] {
                    let speed = (state.vel_bps[0] * state.vel_bps[0]
                        + state.vel_bps[1] * state.vel_bps[1]
                        + state.vel_bps[2] * state.vel_bps[2])
                        .sqrt();
                    for (ev_name, min_speed) in &col.events {
                        if speed >= *min_speed
                            && let Some(effects) = def.events.get(ev_name)
                        {
                            for eff in effects {
                                collision_events.push((eff.effect.clone(), eff.is_emitter));
                            }
                        }
                    }
                    if col.expire_on_contact {
                        expired_by_collision = true;
                        p.remove();
                    } else {
                        for i in 0..3 {
                            if hit[i] {
                                state.vel_bps[i] = -state.vel_bps[i] * col.restitution;
                            }
                        }
                        if col.collision_drag > 0.0 {
                            let cdrag = (-col.collision_drag * DT).exp();
                            for c in &mut state.vel_bps {
                                *c *= cdrag;
                            }
                        }
                    }
                }
            } else {
                p.set_pos([
                    p.position[0] + d[0],
                    p.position[1] + d[1],
                    p.position[2] + d[2],
                ]);
            }
        }

        if let Some(dir_exprs) = &def.parametric_direction {
            let d = eval_vec3(dir_exprs, &mut ctx);
            let rotated = if def.local_rotation {
                state.emitter_rotation * FVec3::from_array(d)
            } else {
                FVec3::from_array(d)
            };
            p.velocity = [
                f64::from(rotated.x),
                f64::from(rotated.y),
                f64::from(rotated.z),
            ];
        } else {
            p.velocity = [
                f64::from(state.vel_bps[0]) * DT_F64,
                f64::from(state.vel_bps[1]) * DT_F64,
                f64::from(state.vel_bps[2]) * DT_F64,
            ];
        }

        // Rotation
        p.o_roll = p.roll;
        if let Some(param_rot) = &def.parametric_rotation {
            state.rot_deg = param_rot.eval(&mut ctx);
            p.roll = state.rot_deg.to_radians();
        } else {
            let rot_accel = def
                .rotation_acceleration
                .as_ref()
                .map_or(0.0, |e| e.eval(&mut ctx));
            let rot_drag = def
                .rotation_drag
                .as_ref()
                .map_or(0.0, |e| e.eval(&mut ctx))
                .max(0.0);
            if rot_drag > 1.0e-4 {
                let e = (-rot_drag * DT).exp();
                state.rot_rate_deg = state.rot_rate_deg * e + (rot_accel / rot_drag) * (1.0 - e);
            } else {
                state.rot_rate_deg += rot_accel * DT;
            }
            state.rot_deg += state.rot_rate_deg * DT;
            p.roll = state.rot_deg.to_radians();
        }

        // Size, tint, UV
        let size_xy = [
            (def.size[0].eval(&mut ctx) * state.size_scale).max(0.0),
            (def.size[1].eval(&mut ctx) * state.size_scale).max(0.0),
        ];
        p.size_xy = Some(size_xy);
        p.size = size_xy[0].max(size_xy[1]);
        p.rgba = eval_tint(&def.tint, &mut ctx);
        p.uv = compute_uv(
            &def.uv,
            &mut ctx,
            state.static_uv_base,
            age_sec,
            state.max_life_sec,
        );
        p.random = p_rand;

        let pos = p.position;
        let rot = state.emitter_rotation;
        let scale = state.emitter_scale;
        if expired_by_collision && !state.expired_events_fired {
            state.expired_events_fired = true;
            for ev_name in &def.particle_expiration_events {
                if let Some(effects) = def.events.get(ev_name) {
                    for eff in effects {
                        collision_events.push((eff.effect.clone(), eff.is_emitter));
                    }
                }
            }
        }
        p.bedrock = Some(state);

        for (effect, is_emitter) in collision_events {
            self.trigger_bedrock_effect(&effect, is_emitter, pos, rot, scale);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::BlockFacts;
    use crate::hud::Rect;
    use crate::world::World;
    use horizon_core::nbt::Tag;
    use horizon_world::{
        DATA_VERSION,
        block_collision::BlockCollisionRegistry,
        collision::CachedCollisionRegistry,
        registry::{BlockRegistry, BlockStateId},
    };
    use std::collections::HashSet;

    fn test_level(test: impl FnOnce(&ParticleLevel<'_>)) {
        let states = || Tag::List(vec![Tag::String("minecraft:air".into())]);
        let registry = BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(DATA_VERSION)),
            ("states", states()),
            ("defaults", Tag::compound([("minecraft:air", Tag::Int(0))])),
        ]))
        .unwrap();
        let cached = CachedCollisionRegistry::from_nbt(
            &Tag::compound([
                ("DataVersion", Tag::Int(DATA_VERSION)),
                ("states", states()),
                ("shapes", Tag::List(vec![])),
                ("cached_shapes", Tag::IntArray(vec![-1])),
            ]),
            &registry,
        )
        .unwrap();
        let collision = BlockCollisionRegistry::new(std::sync::Arc::new(cached)).unwrap();
        let facts = BlockFacts {
            states: vec![],
            air: BlockStateId(0),
            woods: HashMap::new(),
            sign_texts: HashMap::new(),
        };
        let world = World::new(BlockStateId(0), 0);
        test(&ParticleLevel {
            world: &world,
            facts: &facts,
            collision: &collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
        });
    }

    #[test]
    fn molang_compiler_evaluates_math_ternaries_and_swapped_random_bounds() {
        let curves = vec!["variable.c".to_owned()];
        let mut curve_map = BTreeMap::new();
        curve_map.insert(
            "variable.c".to_owned(),
            BedrockCurve {
                kind: CurveType::Linear,
                input: MolangExpr::parse("v.particle_age", &[]).unwrap(),
                horizontal_range: MolangExpr::parse("v.particle_lifetime", &[]).unwrap(),
                nodes: vec![0.0, 2.0, 4.0],
            },
        );
        let mut rng = LegacyRandom::new(42);
        let mut ctx = MolangContext {
            particle_age: 0.5,
            particle_lifetime: 1.0,
            particle_random: [0.2, 0.5, 0.8, 0.1],
            emitter_age: 0.25,
            emitter_lifetime: 2.0,
            emitter_random: [0.3; 4],
            emitter_scale: 1.5,
            dig_uv: [0.25, 0.5, 0.75, 1.0],
            curves: &curve_map,
            random: &mut rng,
        };
        let e = MolangExpr::parse(
            "v.particle_random_1 < 0.25 ? math.cos(90)*10 + math.sin(90)*4 : -1",
            &curves,
        )
        .unwrap();
        assert!((e.eval(&mut ctx) - 4.0).abs() < 1.0e-5);

        let neg_mul = MolangExpr::parse("-15*variable.particle_random_2-4", &curves).unwrap();
        assert!((neg_mul.eval(&mut ctx) - (-11.5)).abs() < 1.0e-5);

        let curve_expr = MolangExpr::parse("0.5 * variable.c", &curves).unwrap();
        assert!((curve_expr.eval(&mut ctx) - 1.0).abs() < 1.0e-5);

        let swapped = MolangExpr::parse("math.random(3, 1)", &[]).unwrap();
        for _ in 0..32 {
            let val = swapped.eval(&mut ctx);
            assert!((1.0..=3.0).contains(&val), "out of range: {val}");
        }

        let pow_floor = MolangExpr::parse("math.floor(math.pow(2, 3) + 0.9)", &[]).unwrap();
        assert_eq!(pow_floor.eval(&mut ctx), 8.0);

        let clamp_swapped = MolangExpr::parse("math.clamp(5, 3, 1)", &[]).unwrap();
        assert_eq!(clamp_swapped.eval(&mut ctx), 3.0);
        let clamp_nan_bounds = MolangExpr::parse("math.clamp(5, 1e39 - 1e39, 10)", &[]).unwrap();
        assert_eq!(clamp_nan_bounds.eval(&mut ctx), 5.0);
        let clamp_nan_val = MolangExpr::parse("math.clamp(1e39 - 1e39, 1, 10)", &[]).unwrap();
        assert_eq!(clamp_nan_val.eval(&mut ctx), 0.0);
    }

    #[test]
    fn curves_evaluate_linear_and_catmull_rom_accurately() {
        let mut rng = LegacyRandom::new(1);
        let empty = BTreeMap::new();
        let linear = BedrockCurve {
            kind: CurveType::Linear,
            input: MolangExpr::Var(MolangVar::ParticleAge),
            horizontal_range: MolangExpr::Var(MolangVar::ParticleLifetime),
            nodes: vec![1.0, 3.0, 1.0],
        };
        // Bedrock 1.10.0 / Snowstorm phantom-endpoint Catmull-Rom: nodes[0] and nodes[n-1]
        // are tangent control points; the curve interpolates nodes[1..=n-2].
        let catmull = BedrockCurve {
            kind: CurveType::CatmullRom,
            input: MolangExpr::Var(MolangVar::ParticleAge),
            horizontal_range: MolangExpr::Var(MolangVar::ParticleLifetime),
            nodes: vec![0.0, 0.0, 0.35, 0.12, 0.0],
        };
        let alternating = BedrockCurve {
            kind: CurveType::CatmullRom,
            input: MolangExpr::Var(MolangVar::ParticleAge),
            horizontal_range: MolangExpr::Var(MolangVar::ParticleLifetime),
            nodes: vec![1.0, -1.0, 1.0, -1.0, 1.0],
        };
        let three_nodes = BedrockCurve {
            kind: CurveType::CatmullRom,
            input: MolangExpr::Var(MolangVar::ParticleAge),
            horizontal_range: MolangExpr::Var(MolangVar::ParticleLifetime),
            nodes: vec![0.0, 2.0, 1.0],
        };
        let two_nodes = BedrockCurve {
            kind: CurveType::CatmullRom,
            input: MolangExpr::Var(MolangVar::ParticleAge),
            horizontal_range: MolangExpr::Var(MolangVar::ParticleLifetime),
            nodes: vec![1.0, 5.0],
        };
        let mut ctx = MolangContext {
            particle_age: 0.0,
            particle_lifetime: 1.0,
            particle_random: [0.0; 4],
            emitter_age: 0.0,
            emitter_lifetime: 1.0,
            emitter_random: [0.0; 4],
            emitter_scale: 1.0,
            dig_uv: [0.0, 0.0, 1.0, 1.0],
            curves: &empty,
            random: &mut rng,
        };
        assert!((linear.eval(&mut ctx) - 1.0).abs() < 1.0e-5);
        assert!((catmull.eval(&mut ctx) - 0.0).abs() < 1.0e-5);
        assert!((alternating.eval(&mut ctx) - (-1.0)).abs() < 1.0e-5);
        assert!((three_nodes.eval(&mut ctx) - 0.0).abs() < 1.0e-5);
        assert!((two_nodes.eval(&mut ctx) - 1.0).abs() < 1.0e-5);

        for t in [0.05, 0.15, 0.25, 0.35, 0.45] {
            ctx.particle_age = t;
            let v = catmull.eval(&mut ctx);
            assert!(v >= 0.0, "unexpected negative undershoot {v} at t={t}");
        }

        ctx.particle_age = 0.25;
        assert!((linear.eval(&mut ctx) - 2.0).abs() < 1.0e-5);
        ctx.particle_age = 0.5;
        assert!((linear.eval(&mut ctx) - 3.0).abs() < 1.0e-5);
        assert!((catmull.eval(&mut ctx) - 0.35).abs() < 1.0e-5);
        assert!((alternating.eval(&mut ctx) - 1.0).abs() < 1.0e-5);
        assert!((three_nodes.eval(&mut ctx) - 2.0).abs() < 1.0e-5);
        assert!((two_nodes.eval(&mut ctx) - 3.0).abs() < 1.0e-5);

        ctx.particle_age = 1.0;
        assert!((catmull.eval(&mut ctx) - 0.12).abs() < 1.0e-5);
        assert!((alternating.eval(&mut ctx) - (-1.0)).abs() < 1.0e-5);
        assert!((three_nodes.eval(&mut ctx) - 1.0).abs() < 1.0e-5);
        assert!((two_nodes.eval(&mut ctx) - 5.0).abs() < 1.0e-5);
    }

    #[test]
    fn bedrock_emitter_spawns_ticks_flipbook_gradient_and_negative_base_uv_safely() {
        let json = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:tail_slash",
                    "basic_render_parameters": {
                        "material": "particles_add",
                        "texture": "testmod:textures/emitter/tail_slash"
                    }
                },
                "curves": {
                    "variable.x": {
                        "type": "linear",
                        "input": "v.particle_age",
                        "horizontal_range": "v.particle_lifetime",
                        "nodes": [2, 1]
                    }
                },
                "components": {
                    "minecraft:emitter_local_space": { "position": true, "rotation": true },
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 0.5 },
                    "minecraft:particle_initial_speed": 0,
                    "minecraft:particle_appearance_billboard": {
                        "size": ["4*variable.x", 2],
                        "facing_camera_mode": "emitter_transform_xz",
                        "uv": {
                            "texture_width": 1280,
                            "texture_height": 128,
                            "flipbook": {
                                "base_UV": [-128, 0],
                                "size_UV": [128, 128],
                                "step_UV": [128, 0],
                                "max_frame": 10,
                                "stretch_to_lifetime": true
                            }
                        }
                    },
                    "minecraft:particle_appearance_tinting": {
                        "color": {
                            "interpolant": "v.particle_age / v.particle_lifetime",
                            "gradient": {
                                "0.0": "#FFFF0000",
                                "1.0": "#0000FF00"
                            }
                        }
                    }
                }
            }
        }"##;
        let source = ResourceSource::indexed(BTreeMap::from([(
            "assets/testmod/particles/nested/tail_slash.particle.json".into(),
            horizon_assets::resource_source::Resource::bytes(json.as_bytes().to_vec()),
        )]));
        let rect = Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 1280,
            h: 128,
        };
        let atlas = HashMap::from([("testmod:emitter/tail_slash".to_owned(), rect)]);
        let mut engine = ParticleEngine::new(&source, &atlas, &HashSet::new());
        // Must NOT register .particle.json in vanilla mod_sets
        assert_eq!(engine.mod_particle_count(), 0);
        assert_eq!(engine.bedrock_registry().len(), 1);
        assert!(engine.spawn_bedrock_emitter(
            "testmod:tail_slash",
            [0.0, 0.0, -4.0],
            Quat::IDENTITY,
            1.0
        ));
        assert!(!engine.spawn_bedrock_emitter("testmod:missing", [0.0; 3], Quat::IDENTITY, 1.0));

        test_level(|level| {
            engine.tick(level);
            assert_eq!(engine.len(), 1);
            let p = engine.live().next().unwrap();
            assert_eq!(p.lifetime, 10);
            assert_eq!(p.size_xy, Some([8.0, 2.0]));
            assert_eq!(p.blend_mode, ParticleBlendMode::Additive);
            assert_eq!(p.orientation, ParticleOrientation::Flat);
            assert!(p.uv[0] >= 0.0 && p.uv[2] <= 1.0);
            assert!((p.rgba[0] - 1.0).abs() < 1e-5);

            for _ in 0..5 {
                engine.tick(level);
            }
            let p = engine.live().next().unwrap();
            assert!(p.size_xy.unwrap()[0] < 8.0);
            assert!(p.rgba[3] < 0.7 && p.rgba[1] > 0.3);
            assert!(p.uv[0] >= 0.0 && p.uv[2] <= 1.0);
        });
    }

    #[test]
    fn bedrock_emitter_events_and_texture_aliases_work() {
        assert_eq!(
            resolve_bedrock_texture("textures/eternal/archies-dinos/particle/smoke"),
            BedrockTexture::Sprite("ec_ad:emitter/smoke".to_owned())
        );
        assert_eq!(
            resolve_bedrock_texture("astemirlib_re:textures/emitter/particles"),
            BedrockTexture::AstemirLibParticles
        );
        assert_eq!(
            resolve_bedrock_texture("atlas.terrain"),
            BedrockTexture::Terrain
        );

        let parent = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:parent",
                    "basic_render_parameters": { "material": "particles_blend", "texture": "testmod:textures/emitter/smoke" }
                },
                "events": {
                    "spawn_child": { "particle_effect": { "effect": "testmod:child", "type": "particle" } }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_once": { "active_time": 0.1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 0.05 },
                    "minecraft:particle_lifetime_events": { "expiration_event": ["spawn_child"] },
                    "minecraft:particle_appearance_billboard": { "size": [0.2, 0.2], "facing_camera_mode": "lookat_xyz" }
                }
            }
        }"##;
        let child = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:child",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/ripples" }
                },
                "components": {
                    "minecraft:emitter_rate_manual": { "max_particles": 10 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 0.5 },
                    "minecraft:particle_appearance_billboard": { "size": [0.5, 0.5], "facing_camera_mode": "emitter_transform_xz" }
                }
            }
        }"##;
        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/particles/parent.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(parent.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/particles/child.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(child.as_bytes().to_vec()),
            ),
        ]));
        let mut engine = ParticleEngine::new(&source, &HashMap::new(), &HashSet::new());
        assert!(engine.spawn_bedrock_emitter("testmod:parent", [0.0; 3], Quat::IDENTITY, 1.0));
        test_level(|level| {
            engine.tick(level);
            assert_eq!(engine.len(), 1);
            // Particle age 0 -> 1 expires (lifetime 1) and triggers `testmod:child`!
            engine.tick(level);
            engine.tick(level);
            assert_eq!(engine.len(), 1);
            let spawned_child = engine.live().next().unwrap();
            assert_eq!(spawned_child.blend_mode, ParticleBlendMode::Opaque);
            assert_eq!(spawned_child.orientation, ParticleOrientation::Flat);
        });
    }

    #[test]
    fn bedrock_expression_lifetime_supports_one_shot_and_timed_expiration() {
        let one_shot = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:expr_oneshot",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_expression": { "activation_expression": 1, "expiration_expression": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_appearance_billboard": { "size": [0.2, 0.2], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let timed = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:expr_timed",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "components": {
                    "minecraft:emitter_rate_steady": { "spawn_rate": 20, "max_particles": 10 },
                    "minecraft:emitter_lifetime_expression": { "activation_expression": 1, "expiration_expression": "v.emitter_age >= 0.15" },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 2.0 },
                    "minecraft:particle_appearance_billboard": { "size": [0.2, 0.2], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/particles/expr_oneshot.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(one_shot.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/particles/expr_timed.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(timed.as_bytes().to_vec()),
            ),
        ]));
        let mut engine = ParticleEngine::new(&source, &HashMap::new(), &HashSet::new());
        test_level(|level| {
            // One-shot: emits once on tick 0, then removes itself.
            assert!(engine.spawn_bedrock_emitter(
                "testmod:expr_oneshot",
                [0.0; 3],
                Quat::IDENTITY,
                1.0
            ));
            engine.tick(level);
            assert_eq!(engine.len(), 1);
            assert_eq!(engine.bedrock_emitter_count(), 0);

            // Timed: emits on ticks 0 (0.00s), 1 (0.05s), 2 (0.10s), expires at tick 3 (0.15s).
            engine.clear();
            assert!(engine.spawn_bedrock_emitter(
                "testmod:expr_timed",
                [0.0; 3],
                Quat::IDENTITY,
                1.0
            ));
            engine.tick(level);
            assert_eq!(engine.len(), 1);
            assert_eq!(engine.bedrock_emitter_count(), 1);
            engine.tick(level);
            assert_eq!(engine.len(), 2);
            assert_eq!(engine.bedrock_emitter_count(), 1);
            engine.tick(level);
            assert_eq!(engine.len(), 3);
            assert_eq!(engine.bedrock_emitter_count(), 1);
            engine.tick(level);
            assert_eq!(engine.len(), 3);
            assert_eq!(engine.bedrock_emitter_count(), 0);
        });
    }

    #[test]
    fn bedrock_uses_emitter_scale_var_only_on_actual_emitter_scale_reference() {
        let with_age_and_curve = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:scale_curve",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "curves": {
                    "variable.emitter": {
                        "type": "linear",
                        "input": "v.particle_age",
                        "horizontal_range": "v.particle_lifetime",
                        "nodes": [1.0, 1.0]
                    }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": { "offset": ["1 + v.emitter_age * 0", 0, 0] },
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_appearance_billboard": { "size": ["0.5 * variable.emitter", 0.5], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let with_real_var = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:scale_var",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_appearance_billboard": { "size": ["0.5 * variable.emitter", 0.5], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let def_curve = BedrockParticleDef::parse(with_age_and_curve).unwrap();
        assert!(!def_curve.uses_emitter_scale_var);
        let def_var = BedrockParticleDef::parse(with_real_var).unwrap();
        assert!(def_var.uses_emitter_scale_var);

        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/particles/scale_curve.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(
                    with_age_and_curve.as_bytes().to_vec(),
                ),
            ),
            (
                "assets/testmod/particles/scale_var.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(with_real_var.as_bytes().to_vec()),
            ),
        ]));
        let mut engine = ParticleEngine::new(&source, &HashMap::new(), &HashSet::new());
        test_level(|level| {
            assert!(engine.spawn_bedrock_emitter(
                "testmod:scale_curve",
                [0.0; 3],
                Quat::IDENTITY,
                3.0
            ));
            engine.tick(level);
            let p = engine.live().next().unwrap();
            assert!((p.position[0] - 3.0).abs() < 1.0e-5);
            assert_eq!(p.size_xy, Some([1.5, 1.5]));

            engine.clear();
            assert!(engine.spawn_bedrock_emitter(
                "testmod:scale_var",
                [0.0; 3],
                Quat::IDENTITY,
                3.0
            ));
            engine.tick(level);
            let p2 = engine.live().next().unwrap();
            assert_eq!(p2.size_xy, Some([1.5, 0.5]));
        });
    }

    #[test]
    fn bedrock_local_rotation_only_rotates_shape_and_direction_when_enabled() {
        let make_json = |id: &str, local_rot: bool| {
            format!(
                r##"{{
                    "format_version": "1.10.0",
                    "particle_effect": {{
                        "description": {{
                            "identifier": "{id}",
                            "basic_render_parameters": {{ "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }}
                        }},
                        "components": {{
                            "minecraft:emitter_local_space": {{ "position": false, "rotation": {local_rot} }},
                            "minecraft:emitter_rate_instant": {{ "num_particles": 1 }},
                            "minecraft:emitter_lifetime_once": {{ "active_time": 1 }},
                            "minecraft:emitter_shape_point": {{ "offset": [1, 0, 0], "direction": [1, 0, 0] }},
                            "minecraft:particle_lifetime_expression": {{ "max_lifetime": 1.0 }},
                            "minecraft:particle_initial_speed": 1.0,
                            "minecraft:particle_appearance_billboard": {{ "size": [0.2, 0.2], "facing_camera_mode": "rotate_xyz" }}
                        }}
                    }}
                }}"##
            )
        };
        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/particles/no_rot.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(
                    make_json("testmod:no_rot", false).into_bytes(),
                ),
            ),
            (
                "assets/testmod/particles/yes_rot.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(
                    make_json("testmod:yes_rot", true).into_bytes(),
                ),
            ),
        ]));
        let mut engine = ParticleEngine::new(&source, &HashMap::new(), &HashSet::new());
        let rot = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        test_level(|level| {
            assert!(engine.spawn_bedrock_emitter("testmod:no_rot", [0.0; 3], rot, 1.0));
            engine.tick(level);
            let p_no = engine.live().next().unwrap();
            assert!((p_no.position[0] - 1.0).abs() < 1.0e-4);
            assert!(p_no.position[2].abs() < 1.0e-4);
            assert!((p_no.velocity[0] - 0.05).abs() < 1.0e-4);
            assert!(p_no.velocity[2].abs() < 1.0e-4);

            engine.clear();
            assert!(engine.spawn_bedrock_emitter("testmod:yes_rot", [0.0; 3], rot, 1.0));
            engine.tick(level);
            let p_yes = engine.live().next().unwrap();
            assert!(p_yes.position[0].abs() < 1.0e-4);
            assert!((p_yes.position[2] - (-1.0)).abs() < 1.0e-4);
            assert!(p_yes.velocity[0].abs() < 1.0e-4);
            assert!((p_yes.velocity[2] - (-0.05)).abs() < 1.0e-4);
            engine.tick(level);
            let p_yes = engine.live().next().unwrap();
            assert!(p_yes.position[0].abs() < 1.0e-4);
            assert!((p_yes.position[2] - (-1.05)).abs() < 1.0e-4);
        });
    }

    #[test]
    fn bedrock_creation_events_o_roll_and_instant_cap_work() {
        let parent = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:create_parent",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "events": {
                    "on_spawn": { "particle_effect": { "effect": "testmod:create_child", "type": "particle" } }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 1 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_lifetime_events": { "creation_event": "on_spawn" },
                    "minecraft:particle_initial_spin": { "rotation": 0, "rotation_rate": 180 },
                    "minecraft:particle_appearance_billboard": { "size": [0.2, 0.2], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let child = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:create_child",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "components": {
                    "minecraft:emitter_rate_manual": { "max_particles": 4 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_appearance_billboard": { "size": [0.5, 0.5], "facing_camera_mode": "flat" }
                }
            }
        }"##;
        let capped = r##"{
            "format_version": "1.10.0",
            "particle_effect": {
                "description": {
                    "identifier": "testmod:capped",
                    "basic_render_parameters": { "material": "particles_alpha", "texture": "testmod:textures/emitter/x" }
                },
                "components": {
                    "minecraft:emitter_rate_instant": { "num_particles": 50000 },
                    "minecraft:emitter_lifetime_once": { "active_time": 1 },
                    "minecraft:emitter_shape_point": {},
                    "minecraft:particle_lifetime_expression": { "max_lifetime": 1.0 },
                    "minecraft:particle_appearance_billboard": { "size": [0.1, 0.1], "facing_camera_mode": "rotate_xyz" }
                }
            }
        }"##;
        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/particles/create_parent.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(parent.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/particles/create_child.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(child.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/particles/capped.particle.json".into(),
                horizon_assets::resource_source::Resource::bytes(capped.as_bytes().to_vec()),
            ),
        ]));
        let mut engine = ParticleEngine::new(&source, &HashMap::new(), &HashSet::new());
        test_level(|level| {
            assert!(engine.spawn_bedrock_emitter(
                "testmod:create_parent",
                [0.0; 3],
                Quat::IDENTITY,
                1.0
            ));
            engine.tick(level);
            // Both parent and creation_event child should be alive on the first tick!
            assert_eq!(engine.len(), 2);
            engine.tick(level);
            let parent_p = engine
                .live()
                .find(|p| p.size_xy == Some([0.2, 0.2]))
                .unwrap();
            let expected_step = 9.0f32.to_radians();
            assert!((parent_p.o_roll - 0.0).abs() < 1.0e-5);
            assert!((parent_p.roll - expected_step).abs() < 1.0e-5);
            engine.tick(level);
            let parent_p = engine
                .live()
                .find(|p| p.size_xy == Some([0.2, 0.2]))
                .unwrap();
            assert!((parent_p.o_roll - expected_step).abs() < 1.0e-5);
            assert!((parent_p.roll - 2.0 * expected_step).abs() < 1.0e-5);

            // Instant rate cap bounds particle spawning cleanly.
            engine.clear();
            assert!(engine.spawn_bedrock_emitter("testmod:capped", [0.0; 3], Quat::IDENTITY, 1.0));
            engine.tick(level);
            assert!(engine.len() <= MAX_PARTICLES);
        });
    }

    #[test]
    fn local_ec_ad_bedrock_particles_all_parse_when_present() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/archies-dinosaurs-java/extracted");
        if !root.exists() {
            return;
        }
        let source = ResourceSource::directory(root);
        let reg = BedrockParticleRegistry::load(&source);
        assert_eq!(
            reg.len(),
            106,
            "expected all 106 ec_ad .particle.json files to parse cleanly"
        );
        for id in [
            "ec_ad:amber",
            "ec_ad:rib_bow_arrow_trail",
            "ec_ad:coralosaurus_swim",
            "ec_ad:coralosaurus_wake_2",
            "ec_ad:coralosaurus_upwater_3",
            "ec_ad:coralosaurus_upwater_event",
            "ec_ad:sculksaur_tail",
            "ec_ad:sculksaur_explosion_3",
            "ec_ad:therimoss_flies",
            "ec_ad:lushsaur_up_ground",
            "ec_ad:lushsaur_roar",
            "ec_ad:chorusoatl_scream_1",
        ] {
            assert!(reg.get(id).is_some(), "missing {id}");
        }
    }
}
