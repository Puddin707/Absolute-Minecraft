//! Generic AstemirLib (`.astemirmodel` binary/JSON & `.astemiranim`) model & keyframe animation loader
//! for Archie's Dinosaurs (`ec_ad`) and attachable/projectile rendering.

use super::{CORNER, FACES, Mob, Part, Polygon, Poses, State, anim_progress};
use horizon_assets::resource_source::ResourceSource;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

const ASTEMIR_MAGIC: &[u8] = b"ASTEMIR-MODEL-1";

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MolangContext {
    pub anim_time: f32,
    pub life_time: f32,
    pub target_x_rotation: f32,
    pub target_y_rotation: f32,
    pub is_sneaking: f32,
    pub lerp_yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MolangVar {
    AnimTime,
    LifeTime,
    TargetXRot,
    TargetYRot,
    IsSneaking,
    LerpYaw,
    Zero,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MolangFn {
    Sin,
    Cos,
    Abs,
    Floor,
    Ceil,
    Sqrt,
    Min,
    Max,
    Clamp,
}

#[derive(Clone, Debug)]
enum ExprNode {
    Num(f32),
    Var(MolangVar),
    Neg(Box<ExprNode>),
    Bin(BinOp, Box<ExprNode>, Box<ExprNode>),
    Call(MolangFn, Vec<ExprNode>),
}

impl ExprNode {
    fn eval(&self, ctx: &MolangContext) -> f32 {
        match self {
            Self::Num(n) => *n,
            Self::Var(v) => match v {
                MolangVar::AnimTime => ctx.anim_time,
                MolangVar::LifeTime => ctx.life_time,
                MolangVar::TargetXRot => ctx.target_x_rotation,
                MolangVar::TargetYRot => ctx.target_y_rotation,
                MolangVar::IsSneaking => ctx.is_sneaking,
                MolangVar::LerpYaw => ctx.lerp_yaw,
                MolangVar::Zero => 0.0,
            },
            Self::Neg(inner) => -inner.eval(ctx),
            Self::Bin(op, a, b) => {
                let lhs = a.eval(ctx);
                let rhs = b.eval(ctx);
                match op {
                    BinOp::Add => lhs + rhs,
                    BinOp::Sub => lhs - rhs,
                    BinOp::Mul => lhs * rhs,
                    BinOp::Div => {
                        if rhs.abs() < 1e-7 {
                            0.0
                        } else {
                            lhs / rhs
                        }
                    }
                }
            }
            Self::Call(f, args) => match f {
                MolangFn::Sin => args.first().map_or(0.0, |x| x.eval(ctx).to_radians().sin()),
                MolangFn::Cos => args.first().map_or(0.0, |x| x.eval(ctx).to_radians().cos()),
                MolangFn::Abs => args.first().map_or(0.0, |x| x.eval(ctx).abs()),
                MolangFn::Floor => args.first().map_or(0.0, |x| x.eval(ctx).floor()),
                MolangFn::Ceil => args.first().map_or(0.0, |x| x.eval(ctx).ceil()),
                MolangFn::Sqrt => args.first().map_or(0.0, |x| x.eval(ctx).max(0.0).sqrt()),
                MolangFn::Min => {
                    let a = args.first().map_or(0.0, |x| x.eval(ctx));
                    let b = args.get(1).map_or(a, |x| x.eval(ctx));
                    a.min(b)
                }
                MolangFn::Max => {
                    let a = args.first().map_or(0.0, |x| x.eval(ctx));
                    let b = args.get(1).map_or(a, |x| x.eval(ctx));
                    a.max(b)
                }
                MolangFn::Clamp => {
                    let v = args.first().map_or(0.0, |x| x.eval(ctx));
                    let lo = args.get(1).map_or(0.0, |x| x.eval(ctx));
                    let hi = args.get(2).map_or(1.0, |x| x.eval(ctx));
                    if lo <= hi {
                        v.clamp(lo, hi)
                    } else {
                        v.clamp(hi, lo)
                    }
                }
            },
        }
    }
}

#[derive(Clone, Debug)]
enum AstemirExpr {
    Const(f32),
    Ast(Arc<ExprNode>),
}

impl Default for AstemirExpr {
    fn default() -> Self {
        Self::Const(0.0)
    }
}

impl AstemirExpr {
    fn eval(&self, ctx: &MolangContext) -> f32 {
        match self {
            Self::Const(v) => *v,
            Self::Ast(node) => node.eval(ctx),
        }
    }

    fn from_json(v: &serde_json::Value) -> Self {
        if let Some(n) = v.as_f64() {
            return Self::Const(n as f32);
        }
        if let Some(b) = v.as_bool() {
            return Self::Const(if b { 1.0 } else { 0.0 });
        }
        if let Some(s) = v.as_str() {
            let trimmed = s.trim();
            if let Ok(n) = trimmed.parse::<f32>() {
                return Self::Const(n);
            }
            if let Some(node) = parse_molang(trimmed) {
                return Self::Ast(Arc::new(node));
            }
        }
        Self::Const(0.0)
    }
}

struct MolangParser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> MolangParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src: src.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.src.len() && self.src[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.src.get(self.pos).copied()
    }

    fn parse_expr(&mut self) -> Option<ExprNode> {
        let mut lhs = self.parse_term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = ExprNode::Bin(BinOp::Add, Box::new(lhs), Box::new(rhs));
                }
                Some(b'-') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = ExprNode::Bin(BinOp::Sub, Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<ExprNode> {
        let mut lhs = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = ExprNode::Bin(BinOp::Mul, Box::new(lhs), Box::new(rhs));
                }
                Some(b'/') => {
                    self.pos += 1;
                    let rhs = self.parse_unary()?;
                    lhs = ExprNode::Bin(BinOp::Div, Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_unary(&mut self) -> Option<ExprNode> {
        match self.peek() {
            Some(b'-') => {
                self.pos += 1;
                Some(ExprNode::Neg(Box::new(self.parse_unary()?)))
            }
            Some(b'+') => {
                self.pos += 1;
                self.parse_unary()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Option<ExprNode> {
        match self.peek()? {
            b'(' => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                if self.peek() != Some(b')') {
                    return None;
                }
                self.pos += 1;
                Some(inner)
            }
            b'0'..=b'9' | b'.' => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_digit() || self.src[self.pos] == b'.')
                {
                    self.pos += 1;
                }
                if self.pos < self.src.len()
                    && (self.src[self.pos] == b'e' || self.src[self.pos] == b'E')
                {
                    self.pos += 1;
                    if self.pos < self.src.len()
                        && (self.src[self.pos] == b'+' || self.src[self.pos] == b'-')
                    {
                        self.pos += 1;
                    }
                    while self.pos < self.src.len() && self.src[self.pos].is_ascii_digit() {
                        self.pos += 1;
                    }
                }
                let text = std::str::from_utf8(&self.src[start..self.pos]).ok()?;
                let val = text.parse::<f32>().ok()?;
                Some(ExprNode::Num(val))
            }
            b'a'..=b'z' | b'A'..=b'Z' | b'_' => {
                let start = self.pos;
                while self.pos < self.src.len()
                    && (self.src[self.pos].is_ascii_alphanumeric()
                        || self.src[self.pos] == b'_'
                        || self.src[self.pos] == b'.')
                {
                    self.pos += 1;
                }
                let ident = std::str::from_utf8(&self.src[start..self.pos])
                    .ok()?
                    .to_ascii_lowercase();
                if self.peek() == Some(b'(') {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if self.peek() != Some(b')') {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.peek() == Some(b',') {
                                self.pos += 1;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.peek() != Some(b')') {
                        return None;
                    }
                    self.pos += 1;
                    let func = match ident.as_str() {
                        "math.sin" | "sin" => MolangFn::Sin,
                        "math.cos" | "cos" => MolangFn::Cos,
                        "math.abs" | "abs" => MolangFn::Abs,
                        "math.floor" | "floor" => MolangFn::Floor,
                        "math.ceil" | "ceil" => MolangFn::Ceil,
                        "math.sqrt" | "sqrt" => MolangFn::Sqrt,
                        "math.min" | "min" => MolangFn::Min,
                        "math.max" | "max" => MolangFn::Max,
                        "math.clamp" | "clamp" => MolangFn::Clamp,
                        _ => return Some(ExprNode::Num(0.0)),
                    };
                    Some(ExprNode::Call(func, args))
                } else {
                    let var = match ident.as_str() {
                        "q.anim_time" | "query.anim_time" => MolangVar::AnimTime,
                        "q.life_time" | "query.life_time" => MolangVar::LifeTime,
                        "q.target_x_rotation"
                        | "query.target_x_rotation"
                        | "v.look_at_target_x_rotation" => MolangVar::TargetXRot,
                        "q.target_y_rotation" | "query.target_y_rotation" => MolangVar::TargetYRot,
                        "q.is_sneaking" | "query.is_sneaking" => MolangVar::IsSneaking,
                        "v.lerp_yaw" => MolangVar::LerpYaw,
                        _ => MolangVar::Zero,
                    };
                    Some(ExprNode::Var(var))
                }
            }
            _ => None,
        }
    }
}

fn parse_molang(src: &str) -> Option<ExprNode> {
    let mut p = MolangParser::new(src);
    let node = p.parse_expr()?;
    p.skip_ws();
    if p.pos == p.src.len() {
        Some(node)
    } else {
        None
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AstemirAnims {
    Map(HashMap<String, AstemirAnim>),
    List(Vec<AstemirNamedAnim>),
}

impl Default for AstemirAnims {
    fn default() -> Self {
        Self::Map(HashMap::new())
    }
}

#[derive(Deserialize)]
struct AstemirNamedAnim {
    name: String,
    #[serde(default)]
    length: f32,
    #[serde(default)]
    r#loop: Option<serde_json::Value>,
    #[serde(default)]
    bones: HashMap<String, AstemirBoneAnim>,
    #[serde(default)]
    #[allow(dead_code)]
    effects: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct AstemirFile {
    #[serde(default)]
    texture_width: f32,
    #[serde(default)]
    texture_height: f32,
    #[serde(default)]
    bones: Vec<AstemirBone>,
    #[serde(default)]
    locators: Vec<AstemirLocator>,
    #[serde(default)]
    animations: AstemirAnims,
}

#[derive(Deserialize)]
struct AstemirLocator {
    name: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    position: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
}

#[derive(Deserialize)]
struct AstemirBone {
    name: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    pivot: [f32; 3],
    #[serde(default)]
    rotation: [f32; 3],
    #[serde(default)]
    cubes: Vec<AstemirCube>,
    #[serde(default = "default_true")]
    visible: bool,
}

#[derive(Deserialize)]
struct AstemirCube {
    origin: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    pivot: Option<[f32; 3]>,
    #[serde(default)]
    rotation: Option<[f32; 3]>,
    #[serde(default)]
    inflate: f32,
    #[serde(default)]
    faces: AstemirFaces,
    #[serde(default = "default_true")]
    visible: bool,
}

#[derive(Default, Deserialize)]
struct AstemirFaces {
    north: Option<AstemirFace>,
    south: Option<AstemirFace>,
    east: Option<AstemirFace>,
    west: Option<AstemirFace>,
    up: Option<AstemirFace>,
    down: Option<AstemirFace>,
}

fn de_opt_opt_string<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

#[derive(Deserialize)]
struct AstemirFace {
    uv: [f32; 4],
    #[serde(default)]
    rotation: f32,
    #[serde(default, deserialize_with = "de_opt_opt_string")]
    texture: Option<Option<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum InterpolationKind {
    #[default]
    Linear,
    Step,
    CatmullRom,
}

impl<'de> Deserialize<'de> for InterpolationKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let opt = Option::<String>::deserialize(deserializer)?;
        Ok(
            match opt.as_deref().map(str::to_ascii_lowercase).as_deref() {
                Some("step") => Self::Step,
                Some("catmullrom" | "catmull_rom") => Self::CatmullRom,
                _ => Self::Linear,
            },
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum AstemirEasing {
    #[default]
    Linear,
    SineIn,
    SineOut,
    SineInOut,
    QuadIn,
    QuadOut,
    QuadInOut,
    CubicIn,
    CubicOut,
    CubicInOut,
    QuartIn,
    QuartOut,
    QuartInOut,
    QuintIn,
    QuintOut,
    QuintInOut,
    ExpoIn,
    ExpoOut,
    ExpoInOut,
    CircIn,
    CircOut,
    CircInOut,
    BackIn,
    BackOut,
    BackInOut,
    ElasticIn,
    ElasticOut,
    BounceOut,
    Spring {
        bounces: f32,
        damping: f32,
    },
}

impl AstemirEasing {
    fn from_id(id: &str) -> Self {
        match id.to_ascii_lowercase().as_str() {
            "sine_in" | "easeinsine" | "in_sine" => Self::SineIn,
            "sine_out" | "easeoutsine" | "out_sine" => Self::SineOut,
            "sine_in_out" | "easeinoutsine" | "in_out_sine" => Self::SineInOut,
            "quad_in" | "easeinquad" | "in_quad" => Self::QuadIn,
            "quad_out" | "easeoutquad" | "out_quad" => Self::QuadOut,
            "quad_in_out" | "easeinoutquad" | "in_out_quad" => Self::QuadInOut,
            "cubic_in" | "easeincubic" | "in_cubic" => Self::CubicIn,
            "cubic_out" | "easeoutcubic" | "out_cubic" => Self::CubicOut,
            "cubic_in_out" | "easeinoutcubic" | "in_out_cubic" => Self::CubicInOut,
            "quart_in" | "easeinquart" | "in_quart" => Self::QuartIn,
            "quart_out" | "easeoutquart" | "out_quart" => Self::QuartOut,
            "quart_in_out" | "easeinoutquart" | "in_out_quart" => Self::QuartInOut,
            "quint_in" | "easeinquint" | "in_quint" => Self::QuintIn,
            "quint_out" | "easeoutquint" | "out_quint" => Self::QuintOut,
            "quint_in_out" | "easeinoutquint" | "in_out_quint" => Self::QuintInOut,
            "expo_in" | "easeinexpo" | "in_expo" => Self::ExpoIn,
            "expo_out" | "easeoutexpo" | "out_expo" => Self::ExpoOut,
            "expo_in_out" | "easeinoutexpo" | "in_out_expo" => Self::ExpoInOut,
            "circ_in" | "easeincirc" | "in_circ" => Self::CircIn,
            "circ_out" | "easeoutcirc" | "out_circ" => Self::CircOut,
            "circ_in_out" | "easeinoutcirc" | "in_out_circ" => Self::CircInOut,
            "back_in" | "easeinback" | "in_back" => Self::BackIn,
            "back_out" | "easeoutback" | "out_back" => Self::BackOut,
            "back_in_out" | "easeinoutback" | "in_out_back" => Self::BackInOut,
            "elastic_in" | "easeinelastic" | "in_elastic" => Self::ElasticIn,
            "elastic_out" | "easeoutelastic" | "out_elastic" => Self::ElasticOut,
            "bounce_out" | "easeoutbounce" | "out_bounce" => Self::BounceOut,
            _ => Self::Linear,
        }
    }

    fn apply(self, a: f32) -> f32 {
        let a = a.clamp(0.0, 1.0);
        if a <= 0.0 {
            return 0.0;
        }
        if a >= 1.0 {
            return 1.0;
        }
        match self {
            Self::Linear => a,
            Self::SineIn => 1.0 - (a * PI * 0.5).cos(),
            Self::SineOut => (a * PI * 0.5).sin(),
            Self::SineInOut => -(PI * a).cos() * 0.5 + 0.5,
            Self::QuadIn => a * a,
            Self::QuadOut => 1.0 - (1.0 - a) * (1.0 - a),
            Self::QuadInOut => {
                if a < 0.5 {
                    2.0 * a * a
                } else {
                    1.0 - (-2.0 * a + 2.0).powi(2) * 0.5
                }
            }
            Self::CubicIn => a * a * a,
            Self::CubicOut => 1.0 - (1.0 - a).powi(3),
            Self::CubicInOut => {
                if a < 0.5 {
                    4.0 * a * a * a
                } else {
                    1.0 - (-2.0 * a + 2.0).powi(3) * 0.5
                }
            }
            Self::QuartIn => a.powi(4),
            Self::QuartOut => 1.0 - (1.0 - a).powi(4),
            Self::QuartInOut => {
                if a < 0.5 {
                    8.0 * a.powi(4)
                } else {
                    1.0 - (-2.0 * a + 2.0).powi(4) * 0.5
                }
            }
            Self::QuintIn => a.powi(5),
            Self::QuintOut => 1.0 - (1.0 - a).powi(5),
            Self::QuintInOut => {
                if a < 0.5 {
                    16.0 * a.powi(5)
                } else {
                    1.0 - (-2.0 * a + 2.0).powi(5) * 0.5
                }
            }
            Self::ExpoIn => (2.0_f32).powf(10.0 * a - 10.0),
            Self::ExpoOut => 1.0 - (2.0_f32).powf(-10.0 * a),
            Self::ExpoInOut => {
                if a < 0.5 {
                    (2.0_f32).powf(20.0 * a - 10.0) * 0.5
                } else {
                    (2.0 - (2.0_f32).powf(-20.0 * a + 10.0)) * 0.5
                }
            }
            Self::CircIn => 1.0 - (1.0 - a * a).max(0.0).sqrt(),
            Self::CircOut => (1.0 - (a - 1.0).powi(2)).max(0.0).sqrt(),
            Self::CircInOut => {
                if a < 0.5 {
                    (1.0 - (1.0 - (2.0 * a).powi(2)).max(0.0).sqrt()) * 0.5
                } else {
                    ((1.0 - (-2.0 * a + 2.0).powi(2)).max(0.0).sqrt() + 1.0) * 0.5
                }
            }
            Self::BackIn => {
                const C1: f32 = 1.701_58;
                const C3: f32 = C1 + 1.0;
                C3 * a * a * a - C1 * a * a
            }
            Self::BackOut => {
                const C1: f32 = 1.701_58;
                const C3: f32 = C1 + 1.0;
                1.0 + C3 * (a - 1.0).powi(3) + C1 * (a - 1.0).powi(2)
            }
            Self::BackInOut => {
                const C1: f32 = 1.701_58;
                const C2: f32 = C1 * 1.525;
                if a < 0.5 {
                    ((2.0 * a).powi(2) * ((C2 + 1.0) * 2.0 * a - C2)) * 0.5
                } else {
                    ((2.0 * a - 2.0).powi(2) * ((C2 + 1.0) * (2.0 * a - 2.0) + C2) + 2.0) * 0.5
                }
            }
            Self::ElasticIn => {
                let c4 = (2.0 * PI) / 3.0;
                -(2.0_f32).powf(10.0 * a - 10.0) * ((a * 10.0 - 10.75) * c4).sin()
            }
            Self::ElasticOut => {
                let c4 = (2.0 * PI) / 3.0;
                (2.0_f32).powf(-10.0 * a) * ((a * 10.0 - 0.75) * c4).sin() + 1.0
            }
            Self::BounceOut => {
                let n1 = 7.5625;
                let d1 = 2.75;
                if a < 1.0 / d1 {
                    n1 * a * a
                } else if a < 2.0 / d1 {
                    let x = a - 1.5 / d1;
                    n1 * x * x + 0.75
                } else if a < 2.5 / d1 {
                    let x = a - 2.25 / d1;
                    n1 * x * x + 0.9375
                } else {
                    let x = a - 2.625 / d1;
                    n1 * x * x + 0.984_375
                }
            }
            Self::Spring { bounces, damping } => {
                let val = 1.0 - (-damping * a).exp() * (bounces * PI * a).cos();
                let end_offset = (-damping).exp() * (bounces * PI).cos();
                val + a * end_offset
            }
        }
    }
}

impl<'de> Deserialize<'de> for AstemirEasing {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let v = serde_json::Value::deserialize(deserializer)?;
        if let Some(s) = v.as_str() {
            return Ok(Self::from_id(s));
        }
        if let Some(obj) = v.as_object() {
            let id = obj.get("id").and_then(|x| x.as_str()).unwrap_or("linear");
            if id.eq_ignore_ascii_case("spring") {
                let bounces = obj.get("bounces").and_then(|x| x.as_f64()).unwrap_or(1.5) as f32;
                let damping = obj.get("damping").and_then(|x| x.as_f64()).unwrap_or(4.0) as f32;
                return Ok(Self::Spring { bounces, damping });
            }
            return Ok(Self::from_id(id));
        }
        Ok(Self::Linear)
    }
}

#[derive(Clone, Deserialize)]
struct AstemirAnim {
    #[serde(default)]
    length: f32,
    #[serde(default)]
    r#loop: Option<serde_json::Value>,
    #[serde(default)]
    bones: HashMap<String, AstemirBoneAnim>,
    #[serde(default)]
    #[allow(dead_code)]
    effects: Option<serde_json::Value>,
    /// True for Bedrock/GeckoLib `.animation.json` files (e.g. Dawn Era `BedrockEntityModel`),
    /// whose bone rotation keyframes use Mojang `+rx, +ry, +rz` sign convention rather than
    /// AstemirLib Re's right-handed `-rx, -ry, +rz`.
    #[serde(default)]
    bedrock_rot: bool,
}

impl AstemirAnim {
    fn is_loop(&self) -> bool {
        match &self.r#loop {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::String(s)) => s.eq_ignore_ascii_case("loop"),
            _ => false,
        }
    }

    fn normalize(&mut self) {
        for ba in self.bones.values_mut() {
            ba.rotation.sort_by(|a, b| a.time.total_cmp(&b.time));
            ba.position.sort_by(|a, b| a.time.total_cmp(&b.time));
            ba.scale.sort_by(|a, b| a.time.total_cmp(&b.time));
            ba.showing.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
    }
}

#[derive(Clone, Deserialize)]
struct AstemirBoneAnim {
    #[serde(default)]
    rotation: Vec<AstemirKeyframe>,
    #[serde(default)]
    position: Vec<AstemirKeyframe>,
    #[serde(default)]
    scale: Vec<AstemirKeyframe>,
    #[serde(default)]
    showing: Vec<AstemirScalarKeyframe>,
    #[serde(default)]
    #[allow(dead_code)]
    rotation_global: bool,
}

#[derive(Clone, Deserialize)]
struct AstemirKeyframe {
    #[serde(default)]
    time: f32,
    #[serde(default, deserialize_with = "de_opt_expr3")]
    value: Option<[AstemirExpr; 3]>,
    #[serde(default, deserialize_with = "de_opt_expr3")]
    pre: Option<[AstemirExpr; 3]>,
    #[serde(default, deserialize_with = "de_opt_expr3")]
    post: Option<[AstemirExpr; 3]>,
    #[serde(default)]
    interpolation: InterpolationKind,
    #[serde(default)]
    easing: Option<AstemirEasing>,
}

impl AstemirKeyframe {
    fn eval_arr(arr: &[AstemirExpr; 3], ctx: &MolangContext) -> [f32; 3] {
        [arr[0].eval(ctx), arr[1].eval(ctx), arr[2].eval(ctx)]
    }

    fn pre_vec(&self, ctx: &MolangContext) -> [f32; 3] {
        self.pre
            .as_ref()
            .or(self.value.as_ref())
            .or(self.post.as_ref())
            .map_or([0.0; 3], |arr| Self::eval_arr(arr, ctx))
    }

    fn post_vec(&self, ctx: &MolangContext) -> [f32; 3] {
        self.post
            .as_ref()
            .or(self.value.as_ref())
            .or(self.pre.as_ref())
            .map_or([0.0; 3], |arr| Self::eval_arr(arr, ctx))
    }
}

#[derive(Clone, Deserialize)]
struct AstemirScalarKeyframe {
    #[serde(default)]
    time: f32,
    #[serde(default, deserialize_with = "de_expr")]
    value: AstemirExpr,
}

fn de_expr<'de, D>(deserializer: D) -> Result<AstemirExpr, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = serde_json::Value::deserialize(deserializer)?;
    Ok(AstemirExpr::from_json(&v))
}

fn de_opt_expr3<'de, D>(deserializer: D) -> Result<Option<[AstemirExpr; 3]>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<serde_json::Value>::deserialize(deserializer)?;
    let Some(v) = opt else {
        return Ok(None);
    };
    if let Some(arr) = v.as_array() {
        let x = arr.first().map(AstemirExpr::from_json).unwrap_or_default();
        let y = arr.get(1).map(AstemirExpr::from_json).unwrap_or_default();
        let z = arr.get(2).map(AstemirExpr::from_json).unwrap_or_default();
        return Ok(Some([x, y, z]));
    }
    if let Some(n) = v.as_f64() {
        let c = n as f32;
        return Ok(Some([
            AstemirExpr::Const(c),
            AstemirExpr::Const(c),
            AstemirExpr::Const(c),
        ]));
    }
    Ok(None)
}

struct CompiledAstemir {
    part: Arc<Part>,
    anims: HashMap<String, AstemirAnim>,
    default_hidden_bones: Vec<String>,
}

#[derive(Default)]
struct AstemirCache {
    source: Option<ResourceSource>,
    models: HashMap<String, Option<Arc<CompiledAstemir>>>,
    anims: HashMap<String, Option<Arc<HashMap<String, AstemirAnim>>>>,
}

static CACHE: OnceLock<RwLock<AstemirCache>> = OnceLock::new();
static WARNED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn cache() -> &'static RwLock<AstemirCache> {
    CACHE.get_or_init(|| RwLock::new(AstemirCache::default()))
}

fn warn_once(key: &str, msg: &str) {
    let set = WARNED.get_or_init(|| Mutex::new(HashSet::new()));
    let mut guard = set
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.len() < 4096 && guard.insert(key.to_owned()) {
        log::warn!("{msg}");
    }
}

/// Synchronizes the Astemir model/animation cache with the active `ResourceSource`.
/// Uses an O(1) generation pointer check (`ResourceSource::same_generation`) under a read lock.
pub fn sync_resource_source(source: &ResourceSource) {
    {
        let guard = cache()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard
            .source
            .as_ref()
            .is_some_and(|s| s.same_generation(source))
        {
            return;
        }
    }
    let mut guard = cache()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard
        .source
        .as_ref()
        .is_some_and(|s| s.same_generation(source))
    {
        return;
    }
    guard.source = Some(source.clone());
    guard.models.clear();
    guard.anims.clear();
}

/// Extracts UTF-8 JSON from either plain JSON bytes or AstemirLib's binary `ASTEMIR-MODEL-1`
/// container (`"ASTEMIR-MODEL-1"` + `u32_le tex_count` + embedded textures + `u32_le json_len` + JSON).
pub fn extract_astemir_json(bytes: &[u8]) -> Result<&str, String> {
    if !bytes.starts_with(ASTEMIR_MAGIC) {
        return std::str::from_utf8(bytes).map_err(|e| format!("invalid UTF-8 JSON: {e}"));
    }
    let mut pos = ASTEMIR_MAGIC.len();
    let read_u32 = |data: &[u8], offset: &mut usize| -> Result<usize, String> {
        let end = offset
            .checked_add(4)
            .ok_or_else(|| "ASTEMIR-MODEL-1 offset overflow".to_owned())?;
        let slice = data
            .get(*offset..end)
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 header".to_owned())?;
        *offset = end;
        Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]) as usize)
    };
    let tex_count = read_u32(bytes, &mut pos)?;
    let min_bytes_needed = tex_count
        .checked_mul(8)
        .ok_or_else(|| "ASTEMIR-MODEL-1 texture count overflow".to_owned())?;
    if bytes.len().saturating_sub(pos) < min_bytes_needed + 4 {
        return Err("truncated ASTEMIR-MODEL-1 texture table".to_owned());
    }
    for _ in 0..tex_count {
        let name_len = read_u32(bytes, &mut pos)?;
        pos = pos
            .checked_add(name_len)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 texture name".to_owned())?;
        let data_len = read_u32(bytes, &mut pos)?;
        pos = pos
            .checked_add(data_len)
            .filter(|&end| end <= bytes.len())
            .ok_or_else(|| "truncated ASTEMIR-MODEL-1 texture data".to_owned())?;
    }
    let json_len = read_u32(bytes, &mut pos)?;
    let json_end = pos
        .checked_add(json_len)
        .filter(|&end| end <= bytes.len())
        .ok_or_else(|| "truncated ASTEMIR-MODEL-1 JSON payload".to_owned())?;
    std::str::from_utf8(&bytes[pos..json_end])
        .map_err(|e| format!("invalid UTF-8 in ASTEMIR-MODEL-1 JSON: {e}"))
}

fn try_compile_geckolib(json_src: &str) -> Result<CompiledAstemir, String> {
    let val: serde_json::Value =
        serde_json::from_str(json_src).map_err(|e| format!("GeckoLib JSON parse error: {e}"))?;
    let geom = val
        .get("minecraft:geometry")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .ok_or_else(|| "not a GeckoLib geometry JSON".to_owned())?;
    let desc = geom.get("description").and_then(|v| v.as_object());
    let tex_w = desc
        .and_then(|d| d.get("texture_width"))
        .and_then(|v| v.as_f64())
        .unwrap_or(64.0) as f32;
    let tex_h = desc
        .and_then(|d| d.get("texture_height"))
        .and_then(|v| v.as_f64())
        .unwrap_or(64.0) as f32;
    let f3 = |v: Option<&serde_json::Value>, def: [f32; 3]| -> [f32; 3] {
        v.and_then(|a| a.as_array())
            .filter(|a| a.len() >= 3)
            .map_or(def, |a| {
                [
                    a[0].as_f64().unwrap_or(def[0] as f64) as f32,
                    a[1].as_f64().unwrap_or(def[1] as f64) as f32,
                    a[2].as_f64().unwrap_or(def[2] as f64) as f32,
                ]
            })
    };
    let mut bones = Vec::new();
    for b in geom
        .get("bones")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let Some(name) = b.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let parent = b
            .get("parent")
            .and_then(|v| v.as_str())
            .map(ToOwned::to_owned);
        let pivot = f3(b.get("pivot"), [0.0, 0.0, 0.0]);
        let rotation = f3(b.get("rotation"), [0.0, 0.0, 0.0]);
        let mut cubes = Vec::new();
        for c in b
            .get("cubes")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
        {
            let origin = f3(c.get("origin"), [0.0, 0.0, 0.0]);
            let size = f3(c.get("size"), [0.0, 0.0, 0.0]);
            let cpivot = c.get("pivot").map(|v| f3(Some(v), [0.0, 0.0, 0.0]));
            let crotation = c.get("rotation").map(|v| f3(Some(v), [0.0, 0.0, 0.0]));
            let inflate = c.get("inflate").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
            let mirror = c.get("mirror").and_then(|v| v.as_bool()).unwrap_or(false);
            let mut faces = AstemirFaces::default();
            if let Some(uv_arr) = c.get("uv").and_then(|v| v.as_array())
                && uv_arr.len() >= 2
            {
                let u = uv_arr[0].as_f64().unwrap_or(0.0) as f32;
                let v = uv_arr[1].as_f64().unwrap_or(0.0) as f32;
                let (w, h, d) = (size[0], size[1], size[2]);
                let mk = |u1: f32, v1: f32, u2: f32, v2: f32| -> Option<AstemirFace> {
                    let (a, b) = if mirror { (u2, u1) } else { (u1, u2) };
                    Some(AstemirFace {
                        uv: [a, v1, b, v2],
                        rotation: 0.0,
                        texture: None,
                    })
                };
                faces.up = mk(u + d + w, v + d, u + d, v);
                faces.down = mk(u + d + w + w, v, u + d + w, v + d);
                if mirror {
                    // Bedrock/Mojang box mirroring swaps +X (`east`) and -X (`west`) face UVs
                    // in addition to flipping horizontal U within every face.
                    faces.east = mk(u + d + w, v + d, u + d + w + d, v + d + h);
                    faces.west = mk(u, v + d, u + d, v + d + h);
                } else {
                    faces.east = mk(u, v + d, u + d, v + d + h);
                    faces.west = mk(u + d + w, v + d, u + d + w + d, v + d + h);
                }
                faces.north = mk(u + d, v + d, u + d + w, v + d + h);
                faces.south = mk(u + d + w + d, v + d, u + 2.0 * (d + w), v + d + h);
            } else if let Some(uv_obj) = c.get("uv").and_then(|v| v.as_object()) {
                let face_of = |key: &str| -> Option<AstemirFace> {
                    let fo = uv_obj.get(key)?.as_object()?;
                    let uv = fo.get("uv")?.as_array()?;
                    let sz = fo.get("uv_size")?.as_array()?;
                    if uv.len() < 2 || sz.len() < 2 {
                        return None;
                    }
                    let u = uv[0].as_f64()? as f32;
                    let v = uv[1].as_f64()? as f32;
                    let su = sz[0].as_f64()? as f32;
                    let sv = sz[1].as_f64()? as f32;
                    Some(AstemirFace {
                        uv: [u, v, u + su, v + sv],
                        rotation: 0.0,
                        texture: None,
                    })
                };
                faces.north = face_of("north");
                faces.south = face_of("south");
                faces.east = face_of("east");
                faces.west = face_of("west");
                faces.up = face_of("up");
                faces.down = face_of("down");
            }
            cubes.push(AstemirCube {
                origin,
                size,
                pivot: cpivot,
                rotation: crotation,
                inflate,
                faces,
                visible: true,
            });
        }
        bones.push(AstemirBone {
            name: name.to_owned(),
            parent,
            pivot,
            rotation,
            cubes,
            visible: true,
        });
    }
    Ok(compile_astemir_file(
        AstemirFile {
            texture_width: tex_w,
            texture_height: tex_h,
            bones,
            locators: Vec::new(),
            animations: AstemirAnims::default(),
        },
        true,
    ))
}

fn try_compile_astemir(json_src: &str) -> Result<CompiledAstemir, String> {
    if json_src.contains("\"minecraft:geometry\"") {
        return try_compile_geckolib(json_src);
    }
    let file: AstemirFile =
        serde_json::from_str(json_src).map_err(|e| format!("Astemir JSON parse error: {e}"))?;
    if file.bones.is_empty() && file.texture_width <= 0.0 {
        return Err("not an Astemir model (vanilla block/particle JSON without bones)".to_owned());
    }
    Ok(compile_astemir_file(file, false))
}

fn compile_astemir_file(mut file: AstemirFile, bedrock_rot: bool) -> CompiledAstemir {
    // Materialize model locators (e.g. `passenger`, `beak_attack`) as zero-cube child parts
    // named `locator:<name>` so `render::part_transform` evaluates them with full parent
    // bone animation inheritance without colliding with bone names.
    for loc in std::mem::take(&mut file.locators) {
        file.bones.push(AstemirBone {
            name: format!("locator:{}", loc.name),
            parent: loc.parent,
            pivot: loc.position,
            rotation: loc.rotation,
            cubes: Vec::new(),
            visible: true,
        });
    }
    let tex = [file.texture_width.max(1.0), file.texture_height.max(1.0)];
    let mut children_map: HashMap<String, Vec<usize>> = HashMap::new();
    let mut root_indices: Vec<usize> = Vec::new();
    let mut bone_visible_map: HashMap<String, bool> = HashMap::with_capacity(file.bones.len());
    let mut bone_parent_map: HashMap<String, Option<String>> =
        HashMap::with_capacity(file.bones.len());
    for (i, b) in file.bones.iter().enumerate() {
        bone_visible_map.insert(b.name.clone(), b.visible);
        bone_parent_map.insert(b.name.clone(), b.parent.clone());
        if let Some(parent) = &b.parent {
            children_map.entry(parent.clone()).or_default().push(i);
        } else {
            root_indices.push(i);
        }
    }
    if root_indices.is_empty() && !file.bones.is_empty() {
        root_indices.push(0);
    }
    let mut extra_hidden_cube_parts: Vec<String> = Vec::new();
    let part = if file.bones.is_empty() {
        Arc::new(empty_part())
    } else if root_indices.len() == 1 {
        Arc::new(build_part_tree(
            root_indices[0],
            &file.bones,
            &children_map,
            [0.0, 0.0, 0.0],
            tex,
            true,
            false,
            bedrock_rot,
            &mut extra_hidden_cube_parts,
        ))
    } else {
        let children = root_indices
            .iter()
            .map(|&ri| {
                build_part_tree(
                    ri,
                    &file.bones,
                    &children_map,
                    [0.0, 0.0, 0.0],
                    tex,
                    false,
                    false,
                    bedrock_rot,
                    &mut extra_hidden_cube_parts,
                )
            })
            .collect();
        Arc::new(Part {
            name: "Model$Root".to_owned(),
            pose: [0.0, 24.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children,
        })
    };
    let mut anims = match file.animations {
        AstemirAnims::Map(m) => m,
        AstemirAnims::List(list) => list
            .into_iter()
            .map(|a| {
                (
                    a.name,
                    AstemirAnim {
                        length: a.length,
                        r#loop: a.r#loop,
                        bones: a.bones,
                        effects: a.effects,
                        bedrock_rot,
                    },
                )
            })
            .collect(),
    };
    let mut showing_targets = HashSet::new();
    for anim in anims.values_mut() {
        anim.normalize();
        for (bone_name, ba) in &anim.bones {
            if !ba.showing.is_empty() {
                showing_targets.insert(bone_name.clone());
            }
        }
    }
    let has_hidden_ancestor = |bone: &AstemirBone| -> bool {
        let mut cur = bone.parent.as_deref();
        let mut steps = 0usize;
        while let Some(parent_name) = cur {
            if steps >= file.bones.len() {
                break;
            }
            steps += 1;
            if bone_visible_map.get(parent_name).copied() == Some(false) {
                return true;
            }
            cur = bone_parent_map.get(parent_name).and_then(Option::as_deref);
        }
        false
    };
    let mut default_hidden_bones = Vec::new();
    for b in &file.bones {
        if !b.visible {
            let ancestor_hidden = has_hidden_ancestor(b);
            if !ancestor_hidden || showing_targets.contains(&b.name) {
                default_hidden_bones.push(b.name.clone());
            }
        }
    }
    default_hidden_bones.extend(extra_hidden_cube_parts);
    CompiledAstemir {
        part,
        anims,
        default_hidden_bones,
    }
}

fn empty_part() -> Part {
    Part {
        name: "empty".to_owned(),
        pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        polygons: Vec::new(),
        children: Vec::new(),
    }
}

fn parse_bedrock_expr3(v: &serde_json::Value) -> Option<[AstemirExpr; 3]> {
    if let Some(arr) = v.as_array() {
        let x = arr.first().map(AstemirExpr::from_json).unwrap_or_default();
        let y = arr.get(1).map(AstemirExpr::from_json).unwrap_or_default();
        let z = arr.get(2).map(AstemirExpr::from_json).unwrap_or_default();
        return Some([x, y, z]);
    }
    if let Some(n) = v.as_f64() {
        let c = n as f32;
        return Some([
            AstemirExpr::Const(c),
            AstemirExpr::Const(c),
            AstemirExpr::Const(c),
        ]);
    }
    None
}

fn parse_bedrock_channel(val: Option<&serde_json::Value>) -> Vec<AstemirKeyframe> {
    let Some(v) = val else {
        return Vec::new();
    };
    if let Some(arr3) = parse_bedrock_expr3(v) {
        return vec![AstemirKeyframe {
            time: 0.0,
            value: Some(arr3),
            pre: None,
            post: None,
            interpolation: InterpolationKind::Linear,
            easing: None,
        }];
    }
    let Some(obj) = v.as_object() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(obj.len());
    for (k, entry) in obj {
        let Ok(time) = k.parse::<f32>() else {
            continue;
        };
        if let Some(arr3) = parse_bedrock_expr3(entry) {
            out.push(AstemirKeyframe {
                time,
                value: Some(arr3),
                pre: None,
                post: None,
                interpolation: InterpolationKind::Linear,
                easing: None,
            });
        } else if let Some(ko) = entry.as_object() {
            let post = ko
                .get("post")
                .or_else(|| ko.get("vector"))
                .and_then(parse_bedrock_expr3);
            let pre = ko.get("pre").and_then(parse_bedrock_expr3);
            let value = ko.get("value").and_then(parse_bedrock_expr3);
            let interpolation = match ko.get("lerp_mode").and_then(|m| m.as_str()) {
                Some("catmullrom" | "catmull_rom") => InterpolationKind::CatmullRom,
                Some("step") => InterpolationKind::Step,
                _ => InterpolationKind::Linear,
            };
            out.push(AstemirKeyframe {
                time,
                value,
                pre,
                post,
                interpolation,
                easing: None,
            });
        }
    }
    out
}

fn try_compile_bedrock_anims(root: &serde_json::Value) -> Option<HashMap<String, AstemirAnim>> {
    let anims_obj = root.get("animations")?.as_object()?;
    let mut map = HashMap::with_capacity(anims_obj.len());
    for (name, def) in anims_obj {
        let Some(def_obj) = def.as_object() else {
            continue;
        };
        let length = def_obj
            .get("animation_length")
            .or_else(|| def_obj.get("length"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32;
        let r#loop = def_obj.get("loop").cloned();
        let mut bones = HashMap::new();
        if let Some(bones_obj) = def_obj.get("bones").and_then(|v| v.as_object()) {
            for (bname, bval) in bones_obj {
                let Some(bo) = bval.as_object() else {
                    continue;
                };
                bones.insert(
                    bname.clone(),
                    AstemirBoneAnim {
                        rotation: parse_bedrock_channel(bo.get("rotation")),
                        position: parse_bedrock_channel(bo.get("position")),
                        scale: parse_bedrock_channel(bo.get("scale")),
                        showing: Vec::new(),
                        rotation_global: false,
                    },
                );
            }
        }
        let mut anim = AstemirAnim {
            length,
            r#loop,
            bones,
            effects: None,
            bedrock_rot: true,
        };
        anim.normalize();
        map.insert(name.clone(), anim);
    }
    Some(map)
}

fn try_compile_player_anims(json_src: &str) -> Result<HashMap<String, AstemirAnim>, String> {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_src)
        && val.get("animations").and_then(|v| v.as_object()).is_some()
        && let Some(map) = try_compile_bedrock_anims(&val)
    {
        return Ok(map);
    }
    let parsed: AstemirAnims =
        serde_json::from_str(json_src).map_err(|e| format!("Astemir anim parse error: {e}"))?;
    let mut map = match parsed {
        AstemirAnims::Map(m) => m,
        AstemirAnims::List(list) => list
            .into_iter()
            .map(|na| {
                (
                    na.name,
                    AstemirAnim {
                        length: na.length,
                        r#loop: na.r#loop,
                        bones: na.bones,
                        effects: na.effects,
                        bedrock_rot: false,
                    },
                )
            })
            .collect(),
    };
    for anim in map.values_mut() {
        anim.normalize();
    }
    Ok(map)
}

/// Evaluates real Bedrock/GeckoLib `animation.json` keyframes for any `dawnera:*` creature.
pub fn anim_dawnera(m: &Mob, s: &State, p: &mut Poses) {
    let Some(raw_mob) = m.kind.id.strip_prefix("dawnera:") else {
        return;
    };
    let folder = match raw_mob {
        "pond_snail" => "snail",
        "falling_tree" | "diplorang" => return,
        other => other,
    };
    let rel = if m.is_baby() {
        format!("entity/{folder}/animation_baby")
    } else {
        format!("entity/{folder}/animation")
    };
    let Some(anims) = load_player_anims("dawnera", &rel, None)
        .or_else(|| load_player_anims("dawnera", &format!("entity/{folder}/animation"), None))
    else {
        return;
    };
    let age_sec = s.age / 20.0;
    let ctx = MolangContext {
        anim_time: age_sec,
        life_time: age_sec,
        target_x_rotation: s.x_rot,
        target_y_rotation: s.y_rot,
        is_sneaking: 0.0,
        lerp_yaw: 0.0,
    };
    let pick = |candidates: &[&str]| -> Option<&AstemirAnim> {
        candidates.iter().find_map(|c| anims.get(*c))
    };

    let moving = s.speed > 0.04;
    let in_water = m.fluids.in_water;

    // 1. Base locomotion / idle clip from the creature's real Bedrock animation file.
    if m.extra.sitting {
        if let Some(a) = pick(&[
            "animation.model.rest",
            "animation.model.sleep",
            "animation.model.idle",
        ]) {
            apply_astemir_anim(a, age_sec, 1.0, &ctx, p);
        }
    } else if in_water {
        if let Some(a) = pick(&[
            "animation.model.swim",
            "animation.model.walk",
            "animation.model.idle",
        ]) {
            apply_astemir_anim(a, age_sec, 1.0, &ctx, p);
        }
    } else if raw_mob == "dimorphodon" && !m.on_ground && m.hurt_time == 0 {
        if let Some(a) = pick(&[
            "animation.model.plans",
            "animation.model.run",
            "animation.model.walk",
        ]) {
            apply_astemir_anim(a, age_sec, 1.0, &ctx, p);
        }
    } else if anims.contains_key("animation.model.land")
        && !anims.contains_key("animation.model.idle")
    {
        // Strictly aquatic creature flopping on land.
        if let Some(a) = pick(&["animation.model.land", "animation.model.swim"]) {
            apply_astemir_anim(a, age_sec, 1.0, &ctx, p);
        }
    } else {
        let move_w = (s.speed * 2.2).clamp(0.0, 1.0);
        if let Some(idle) = pick(&["animation.model.idle", "animation.model.swim"]) {
            apply_astemir_anim(idle, age_sec, 1.0 - move_w * 0.75, &ctx, p);
        }
        if moving {
            // Monotonic walk phase (distance walked) instead of `age * speed`: the old phase
            // ran backwards whenever the mob slowed down or its knockback ended. `limbSwing` is
            // in vanilla stride units; 0.12 puts a Bedrock walk clip at about one stride a second
            // (the same conversion the other Bedrock animation path uses).
            let walk_pos = (if m.is_baby() { s.pos / 3.0 } else { s.pos }) * 0.12;
            // Smooth walk <-> run crossfade over the speed band; it never snaps when hit.
            let run_w = ((s.speed - 0.25) / 0.4).clamp(0.0, 1.0);
            if run_w < 1.0
                && let Some(a) = pick(&[
                    "animation.model.walk",
                    "animation.model.run",
                    "animation.model.swim",
                ])
            {
                apply_astemir_anim(a, walk_pos, move_w * (1.0 - run_w), &ctx, p);
            }
            if run_w > 0.0
                && let Some(a) = pick(&[
                    "animation.model.run",
                    "animation.model.walk",
                    "animation.model.swim",
                ])
            {
                apply_astemir_anim(a, walk_pos, move_w * run_w, &ctx, p);
            }
        }
    }

    // 2. Attack / roar overlay driven forward (`0.0 -> 1.0`) by `tick_swing` (`s.swing`).
    let swing = s.swing.max(m.anim.attack_anim);
    if swing > 0.01
        && let Some(atk) = pick(&[
            "animation.model.attack",
            "animation.model.attack1",
            "animation.model.roar",
            "animation.model.roar1",
        ])
    {
        let dur = if atk.length > 0.01 { atk.length } else { 0.6 };
        let atk_t = swing.clamp(0.0, 1.0) * dur;
        apply_astemir_anim(atk, atk_t, 0.9, &ctx, p);
    }

    // 3. Subtle natural head & neck tracking toward player/target (`neck` and `neck1`/`neck2`).
    let hy = s.y_rot.clamp(-45.0, 45.0).to_radians();
    let hx = s.x_rot.clamp(-30.0, 30.0).to_radians();
    let head = p.get("head");
    head[3] += hx * 0.55;
    head[4] += hy * 0.55;
    let neck = p.get("neck");
    neck[3] += hx * 0.25;
    neck[4] += hy * 0.25;
    let neck1 = p.get("neck1");
    neck1[3] += hx * 0.15;
    neck1[4] += hy * 0.15;
    let neck2 = p.get("neck2");
    neck2[3] += hx * 0.15;
    neck2[4] += hy * 0.15;

    // Baked tack/armor bones stay hidden until the creature is actually equipped,
    // so a wild ceratosaurus/triceratops doesn't wear a floating saddle and helmet.
    let armor_on = m.extra.flag2;
    let saddle_on = m.extra.saddled();
    for bone in [
        "armor1",
        "armor2",
        "armor3",
        "armor4",
        "armor5",
        "armor6",
        "armor_b",
        "armor_n",
        "armor_k1",
        "armor_k2",
        "armor_leg1",
        "armor_leg2",
        "armor_nose",
        "armor_t",
        "crest_armor",
        "side_armor",
        "helmet",
    ] {
        p.visible(bone, armor_on);
    }
    for bone in [
        "saddle", "harness", "harness1", "harness2", "reins", "reins1", "reins2",
    ] {
        p.visible(bone, saddle_on);
    }
    p.visible("collar", m.extra.tame);
}

fn load_compiled_model_from_source_opt(
    source: Option<&ResourceSource>,
    ns: &str,
    rel: &str,
    fallback: Option<&'static str>,
) -> Option<Arc<CompiledAstemir>> {
    if let Some(src) = source {
        let ast_path = format!("assets/{ns}/models/{rel}.astemirmodel");
        if let Ok(bytes) = src.read(&ast_path) {
            match extract_astemir_json(&bytes).and_then(try_compile_astemir) {
                Ok(compiled) => return Some(Arc::new(compiled)),
                Err(err) => warn_once(&ast_path, &format!("{ast_path}: {err}")),
            }
        }
        let json_path = format!("assets/{ns}/models/{rel}.json");
        if let Ok(bytes) = src.read(&json_path) {
            match extract_astemir_json(&bytes).and_then(try_compile_astemir) {
                Ok(compiled) => return Some(Arc::new(compiled)),
                Err(err) => {
                    if !err.starts_with("not an Astemir model") {
                        warn_once(&json_path, &format!("{json_path}: {err}"));
                    }
                }
            }
        }
        let geo_path = format!("assets/{ns}/geo/{rel}.json");
        if let Ok(bytes) = src.read(&geo_path) {
            match extract_astemir_json(&bytes).and_then(try_compile_astemir) {
                Ok(compiled) => return Some(Arc::new(compiled)),
                Err(err) => warn_once(&geo_path, &format!("{geo_path}: {err}")),
            }
        }
    }
    if let Some(fb) = fallback {
        match try_compile_astemir(fb) {
            Ok(compiled) => return Some(Arc::new(compiled)),
            Err(err) => warn_once(
                &format!("{ns}:{rel}:fb"),
                &format!("{ns}:{rel} fallback: {err}"),
            ),
        }
    }
    None
}

fn load_compiled_model(
    ns: &str,
    rel: &str,
    fallback: Option<&'static str>,
) -> Option<Arc<CompiledAstemir>> {
    let key = format!("{ns}:{rel}");
    let src_snapshot = {
        let guard = cache()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = guard.models.get(&key) {
            return entry.clone();
        }
        guard.source.clone()
    };
    let loaded = load_compiled_model_from_source_opt(src_snapshot.as_ref(), ns, rel, fallback);
    let mut guard = cache()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let same_gen = match (&guard.source, &src_snapshot) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_generation(b),
        _ => false,
    };
    if same_gen {
        return guard.models.entry(key).or_insert(loaded).clone();
    }
    loaded
}

fn load_player_anims_from_source_opt(
    source: Option<&ResourceSource>,
    ns: &str,
    rel: &str,
    fallback: Option<&'static str>,
) -> Option<Arc<HashMap<String, AstemirAnim>>> {
    if let Some(src) = source {
        for ext in ["astemiranim", "json"] {
            let path = format!("assets/{ns}/animations/{rel}.{ext}");
            if let Ok(bytes) = src.read(&path) {
                match std::str::from_utf8(&bytes)
                    .map_err(|e| format!("invalid UTF-8: {e}"))
                    .and_then(try_compile_player_anims)
                {
                    Ok(map) => return Some(Arc::new(map)),
                    Err(err) => warn_once(&path, &format!("{path}: {err}")),
                }
            }
        }
    }
    if let Some(fb) = fallback {
        match try_compile_player_anims(fb) {
            Ok(map) => return Some(Arc::new(map)),
            Err(err) => warn_once(
                &format!("{ns}:{rel}:anim_fb"),
                &format!("{ns}:{rel} anim fallback: {err}"),
            ),
        }
    }
    None
}

fn load_player_anims(
    ns: &str,
    rel: &str,
    fallback: Option<&'static str>,
) -> Option<Arc<HashMap<String, AstemirAnim>>> {
    let key = format!("{ns}:{rel}");
    let src_snapshot = {
        let guard = cache()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = guard.anims.get(&key) {
            return entry.clone();
        }
        guard.source.clone()
    };
    let loaded = load_player_anims_from_source_opt(src_snapshot.as_ref(), ns, rel, fallback);
    let mut guard = cache()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let same_gen = match (&guard.source, &src_snapshot) {
        (None, None) => true,
        (Some(a), Some(b)) => a.same_generation(b),
        _ => false,
    };
    if same_gen {
        return guard.anims.entry(key).or_insert(loaded).clone();
    }
    loaded
}

fn add_per_face_box(out: &mut Vec<Polygon>, tex: [f32; 2], pivot: [f32; 3], cube: &AstemirCube) {
    let inf = cube.inflate;
    let [ox, oy, oz] = cube.origin;
    let [sx, sy, sz] = cube.size;
    let [px, py, pz] = pivot;
    // Blockbench / Bedrock / AstemirLib uses +X = entity's right, +Y = up, -Z = front.
    // Mojang / Horizon ModelPart space (drawn under `scale(-1, -1, 1)`) uses -X = entity's right,
    // +Y = down, -Z = front — a 180° rotation about +Z (`(x, y, z) -> (-x, -y, +z)`, det = +1).
    let lo = [px - (ox + sx) - inf, py - (oy + sy) - inf, oz - pz - inf];
    let hi = [px - ox + inf, py - oy + inf, oz + sz - pz + inf];
    let corner = |i: usize| -> [f32; 3] {
        std::array::from_fn(|a| if CORNER[i][a] { hi[a] } else { lo[a] })
    };
    let valid_face = |f: &AstemirFace| -> Option<([f32; 4], f32)> {
        // Explicit `"texture": null` (`Some(None)`) or `[0, 0, 0, 0]` zero-UV indicates an untextured face;
        // omitted `"texture"` (`None`) is standard in Blockbench/Astemir models and uses the model's texture.
        if matches!(f.texture, Some(None)) || f.uv == [0.0, 0.0, 0.0, 0.0] {
            None
        } else {
            Some((f.uv, f.rotation))
        }
    };
    // Because X is negated, Astemir `+X` (`east`) maps to Mojang `-X` (`FACES[2]`)
    // and Astemir `-X` (`west`) maps to Mojang `+X` (`FACES[4]`).
    let face_uvs = [
        cube.faces.up.as_ref().and_then(valid_face),
        cube.faces.down.as_ref().and_then(valid_face),
        cube.faces.east.as_ref().and_then(valid_face),
        cube.faces.north.as_ref().and_then(valid_face),
        cube.faces.west.as_ref().and_then(valid_face),
        cube.faces.south.as_ref().and_then(valid_face),
    ];
    for (face_idx, ((corners, base_normal), maybe_uv)) in FACES.iter().zip(face_uvs).enumerate() {
        let Some(([u1, v1, u2, v2], rot_deg)) = maybe_uv else {
            continue;
        };
        // Astemir/Blockbench stores `up` as `[u_right, v_back, u_left, v_front]` and `down` as
        // `[u_right, v_front, u_left, v_back]`; reversing the U/V pair on top/bottom matches
        // Mojang's `box_rects[0..2]` bit-for-bit, while side faces match directly.
        let mut uvs = if face_idx < 2 {
            [(u1, v2), (u2, v2), (u2, v1), (u1, v1)]
        } else {
            [(u2, v1), (u1, v1), (u1, v2), (u2, v2)]
        };
        let steps = ((rot_deg / 90.0).round() as i32).rem_euclid(4) as usize;
        uvs.rotate_right(steps);
        let vertices: [[f32; 5]; 4] = std::array::from_fn(|k| {
            let [x, y, z] = corner(corners[k]);
            [x, y, z, uvs[k].0 / tex[0], uvs[k].1 / tex[1]]
        });
        out.push(Polygon {
            normal: *base_normal,
            vertices,
            cull_back: false,
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn build_part_tree(
    bone_idx: usize,
    bones: &[AstemirBone],
    children_map: &HashMap<String, Vec<usize>>,
    parent_pivot: [f32; 3],
    tex: [f32; 2],
    is_root: bool,
    ancestor_hidden: bool,
    bedrock_rot: bool,
    extra_hidden_cube_parts: &mut Vec<String>,
) -> Part {
    let bone = &bones[bone_idx];
    let chain_hidden = ancestor_hidden || !bone.visible;
    let pos = if is_root {
        [-bone.pivot[0], 24.0 - bone.pivot[1], bone.pivot[2]]
    } else {
        [
            -(bone.pivot[0] - parent_pivot[0]),
            -(bone.pivot[1] - parent_pivot[1]),
            bone.pivot[2] - parent_pivot[2],
        ]
    };
    let rot_sign_xy = if bedrock_rot { 1.0 } else { -1.0 };
    // Bedrock `.geo.json` (`BedrockEntityModel` / GeckoLib) uses Mojang ModelPart signs `[+rx, +ry, +rz]`,
    // whereas AstemirLib Re `.astemirmodel` under `S = diag(-1, -1, +1)` maps to `[-rx, -ry, +rz]`.
    let rot = [
        rot_sign_xy * bone.rotation[0].to_radians(),
        rot_sign_xy * bone.rotation[1].to_radians(),
        bone.rotation[2].to_radians(),
    ];
    let mut polygons = Vec::new();
    let mut children = Vec::new();
    for (ci, cube) in bone.cubes.iter().enumerate() {
        let hidden_cube_in_visible_bone = !cube.visible && !chain_hidden;
        if let Some(c_rot) = cube.rotation {
            let cp = cube.pivot.unwrap_or(bone.pivot);
            let mut c_polys = Vec::new();
            add_per_face_box(&mut c_polys, tex, cp, cube);
            let child_name = format!("{}_c{ci}", bone.name);
            if hidden_cube_in_visible_bone {
                extra_hidden_cube_parts.push(child_name.clone());
            }
            children.push(Part {
                name: child_name,
                pose: [
                    -(cp[0] - bone.pivot[0]),
                    -(cp[1] - bone.pivot[1]),
                    cp[2] - bone.pivot[2],
                    rot_sign_xy * c_rot[0].to_radians(),
                    rot_sign_xy * c_rot[1].to_radians(),
                    c_rot[2].to_radians(),
                    1.0,
                    1.0,
                    1.0,
                ],
                polygons: c_polys,
                children: Vec::new(),
            });
        } else if hidden_cube_in_visible_bone {
            let mut c_polys = Vec::new();
            add_per_face_box(&mut c_polys, tex, bone.pivot, cube);
            let child_name = format!("{}_c{ci}", bone.name);
            extra_hidden_cube_parts.push(child_name.clone());
            children.push(Part {
                name: child_name,
                pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: c_polys,
                children: Vec::new(),
            });
        } else {
            add_per_face_box(&mut polygons, tex, bone.pivot, cube);
        }
    }
    if let Some(kids) = children_map.get(&bone.name) {
        for &ki in kids {
            children.push(build_part_tree(
                ki,
                bones,
                children_map,
                bone.pivot,
                tex,
                false,
                chain_hidden,
                bedrock_rot,
                extra_hidden_cube_parts,
            ));
        }
    }
    Part {
        name: bone.name.clone(),
        pose: [
            pos[0], pos[1], pos[2], rot[0], rot[1], rot[2], 1.0, 1.0, 1.0,
        ],
        polygons,
        children,
    }
}

fn sample_keyframes(
    kfs: &[AstemirKeyframe],
    t: f32,
    ctx: &MolangContext,
    wrap: Option<f32>,
) -> [f32; 3] {
    if kfs.is_empty() {
        return [0.0; 3];
    }
    if kfs.len() == 1 {
        return kfs[0].post_vec(ctx);
    }
    if t < kfs[0].time {
        return kfs[0].pre_vec(ctx);
    }
    let last = kfs.len() - 1;
    if t >= kfs[last].time {
        let kf = &kfs[last];
        return kf
            .post
            .as_ref()
            .or(kf.value.as_ref())
            .or(kf.pre.as_ref())
            .map_or([0.0; 3], |arr| AstemirKeyframe::eval_arr(arr, ctx));
    }
    let idx = kfs.partition_point(|k| k.time <= t).saturating_sub(1);
    let prev = &kfs[idx];
    let next = &kfs[(idx + 1).min(last)];
    if prev.interpolation == InterpolationKind::Step {
        return prev.post_vec(ctx);
    }
    let dt = next.time - prev.time;
    if dt <= 1e-6 {
        return next.post_vec(ctx);
    }
    let raw_a = ((t - prev.time) / dt).clamp(0.0, 1.0);
    let a = prev.easing.map_or(raw_a, |e| e.apply(raw_a));
    let p1 = prev.post_vec(ctx);
    let p2 = next.pre_vec(ctx);
    if prev.interpolation == InterpolationKind::CatmullRom
        || next.interpolation == InterpolationKind::CatmullRom
    {
        let p0 = if idx == 0 {
            match wrap {
                // Loop seam: the neighbour before the first keyframe is the last one a
                // period earlier, so its value gives the seam tangent.
                Some(_) => kfs[last].post_vec(ctx),
                None => kfs[0].post_vec(ctx),
            }
        } else {
            kfs[idx - 1].post_vec(ctx)
        };
        let p3 = if idx + 2 > last {
            match wrap {
                Some(_) => kfs[0].pre_vec(ctx),
                None => kfs[last].pre_vec(ctx),
            }
        } else {
            kfs[idx + 2].pre_vec(ctx)
        };
        let a2 = a * a;
        let a3 = a2 * a;
        return std::array::from_fn(|c| {
            0.5 * ((2.0 * p1[c])
                + (-p0[c] + p2[c]) * a
                + (2.0 * p0[c] - 5.0 * p1[c] + 4.0 * p2[c] - p3[c]) * a2
                + (-p0[c] + 3.0 * p1[c] - 3.0 * p2[c] + p3[c]) * a3)
        });
    }
    [
        p1[0] + (p2[0] - p1[0]) * a,
        p1[1] + (p2[1] - p1[1]) * a,
        p1[2] + (p2[2] - p1[2]) * a,
    ]
}

fn sample_showing(kfs: &[AstemirScalarKeyframe], t: f32, ctx: &MolangContext) -> Option<bool> {
    if kfs.is_empty() {
        return None;
    }
    if t < kfs[0].time {
        return None;
    }
    let idx = kfs.partition_point(|k| k.time <= t).saturating_sub(1);
    Some(kfs[idx].value.eval(ctx) > 0.5)
}

fn anim_eval_time(anim: &AstemirAnim, age_sec: f32) -> f32 {
    if anim.is_loop() {
        if anim.length > 0.0 {
            age_sec.rem_euclid(anim.length)
        } else {
            age_sec
        }
    } else if anim.length > 0.0 {
        age_sec.clamp(0.0, anim.length)
    } else {
        0.0
    }
}

fn map_player_bone(bone: &str, mirror: bool) -> Option<&'static str> {
    match bone {
        "waist" | "Body" | "body" => Some("body"),
        "head" => Some("head"),
        "rightArm" => Some(if mirror { "left_arm" } else { "right_arm" }),
        "leftArm" => Some(if mirror { "right_arm" } else { "left_arm" }),
        "rightLeg" => Some(if mirror { "left_leg" } else { "right_leg" }),
        "leftLeg" => Some(if mirror { "right_leg" } else { "left_leg" }),
        _ => None,
    }
}

fn apply_player_astemir_anim(
    anim: &AstemirAnim,
    age_sec: f32,
    weight: f32,
    mirror: bool,
    exclude_legs: bool,
    ctx: &MolangContext,
    p: &mut Poses,
) {
    if weight <= 0.0 {
        return;
    }
    let t = anim_eval_time(anim, age_sec);
    let mut local_ctx = *ctx;
    local_ctx.anim_time = t;
    let wrap = if anim.is_loop() && anim.length > 0.01 {
        Some(anim.length)
    } else {
        None
    };
    let mx = if mirror { -1.0 } else { 1.0 };
    for (bone, ba) in &anim.bones {
        if exclude_legs && (bone == "leftLeg" || bone == "rightLeg") {
            continue;
        }
        let Some(target) = map_player_bone(bone, mirror) else {
            continue;
        };
        if !ba.rotation.is_empty() {
            let r = sample_keyframes(&ba.rotation, t, &local_ctx, wrap);
            let pose = p.get(target);
            pose[3] -= r[0].to_radians() * weight;
            pose[4] -= r[1].to_radians() * weight * mx;
            pose[5] += r[2].to_radians() * weight * mx;
        }
        if !ba.position.is_empty() {
            let pos = sample_keyframes(&ba.position, t, &local_ctx, wrap);
            let pose = p.get(target);
            pose[0] -= pos[0] * weight * mx;
            pose[1] -= pos[1] * weight;
            pose[2] += pos[2] * weight;
        }
    }
}

fn apply_astemir_anim(
    anim: &AstemirAnim,
    age_sec: f32,
    weight: f32,
    ctx: &MolangContext,
    p: &mut Poses,
) {
    if weight <= 0.001 {
        return;
    }
    let t = anim_eval_time(anim, age_sec);
    let mut local_ctx = *ctx;
    local_ctx.anim_time = t;
    let wrap = if anim.is_loop() && anim.length > 0.01 {
        Some(anim.length)
    } else {
        None
    };
    for (bone, ba) in &anim.bones {
        if let Some(vis) = sample_showing(&ba.showing, t, &local_ctx) {
            p.visible(bone, vis);
        }
        if !ba.rotation.is_empty() {
            let r = sample_keyframes(&ba.rotation, t, &local_ctx, wrap);
            let pose = p.get(bone);
            let rot_sign_xy = if anim.bedrock_rot { 1.0 } else { -1.0 };
            if ba.rotation_global {
                // `rotation_global` keyframes are authored in model space: they pull the
                // bone toward the authored rotation instead of adding on top of its parent.
                let target = [
                    rot_sign_xy * r[0].to_radians(),
                    rot_sign_xy * r[1].to_radians(),
                    r[2].to_radians(),
                ];
                for c in 0..3 {
                    pose[3 + c] = pose[3 + c] * (1.0 - weight) + target[c] * weight;
                }
            } else {
                pose[3] += rot_sign_xy * r[0].to_radians() * weight;
                pose[4] += rot_sign_xy * r[1].to_radians() * weight;
                pose[5] += r[2].to_radians() * weight;
            }
        }
        if !ba.position.is_empty() {
            let pos = sample_keyframes(&ba.position, t, &local_ctx, wrap);
            let pose = p.get(bone);
            pose[0] -= pos[0] * weight;
            pose[1] -= pos[1] * weight;
            pose[2] += pos[2] * weight;
        }
        if !ba.scale.is_empty() {
            let sc = sample_keyframes(&ba.scale, t, &local_ctx, wrap);
            let pose = p.get(bone);
            pose[6] *= 1.0 + (sc[0] - 1.0) * weight;
            pose[7] *= 1.0 + (sc[1] - 1.0) * weight;
            pose[8] *= 1.0 + (sc[2] - 1.0) * weight;
        }
    }
}

/// Splits `"ns:models/attachable/foo"` or `"ns:foo"` into `(ns, rel)` relative to `models/` or `animations/`.
pub fn split_asset_key<'a>(asset: &'a str, strip_prefix: &str) -> (&'a str, &'a str) {
    let (ns, rest) = asset.split_once(':').unwrap_or(("minecraft", asset));
    let rel = rest.strip_prefix(strip_prefix).unwrap_or(rest);
    (ns, rel)
}

/// Dynamically loads a compiled Astemir model (`assets/<ns>/models/<rel>.{astemirmodel,json}`)
/// using the synced `ResourceSource`.
pub fn model_by_key(namespace: &str, relative_path: &str) -> Option<Arc<Part>> {
    load_compiled_model(namespace, relative_path, None).map(|c| c.part.clone())
}

/// Loads a compiled Astemir model directly from `source` without touching the global cache.
pub fn model_by_key_from_source(
    source: &ResourceSource,
    namespace: &str,
    relative_path: &str,
) -> Option<Arc<Part>> {
    load_compiled_model_from_source_opt(Some(source), namespace, relative_path, None)
        .map(|c| c.part.clone())
}

/// Applies `"visible": false` defaults from a compiled Astemir model onto `Poses`.
pub fn apply_default_visibility(namespace: &str, relative_path: &str, p: &mut Poses) {
    if let Some(compiled) = load_compiled_model(namespace, relative_path, None) {
        for bone in &compiled.default_hidden_bones {
            p.visible(bone, false);
        }
    }
}

/// Applies `"visible": false` defaults directly from `source`.
pub fn apply_default_visibility_from_source(
    source: &ResourceSource,
    namespace: &str,
    relative_path: &str,
    p: &mut Poses,
) {
    if let Some(compiled) =
        load_compiled_model_from_source_opt(Some(source), namespace, relative_path, None)
    {
        for bone in &compiled.default_hidden_bones {
            p.visible(bone, false);
        }
    }
}

/// Applies a named animation clip from a model (`assets/<ns>/models/<rel>.{astemirmodel,json}`).
pub fn apply_model_anim(
    namespace: &str,
    relative_path: &str,
    anim_name: &str,
    age_sec: f32,
    weight: f32,
    ctx: &MolangContext,
    p: &mut Poses,
) -> bool {
    let Some(compiled) = load_compiled_model(namespace, relative_path, None) else {
        return false;
    };
    let Some(anim) = compiled.anims.get(anim_name) else {
        return false;
    };
    apply_astemir_anim(anim, age_sec, weight, ctx, p);
    true
}

/// Sampling parameters for [`apply_model_anim_from_source`].
#[derive(Clone, Copy, Debug)]
pub struct AnimSampleParams<'a> {
    pub age_sec: f32,
    pub weight: f32,
    pub ctx: &'a MolangContext,
}

/// Applies a named animation clip from a model read directly from `source`.
pub fn apply_model_anim_from_source(
    source: &ResourceSource,
    namespace: &str,
    relative_path: &str,
    anim_name: &str,
    sample: &AnimSampleParams<'_>,
    p: &mut Poses,
) -> bool {
    let Some(compiled) =
        load_compiled_model_from_source_opt(Some(source), namespace, relative_path, None)
    else {
        return false;
    };
    let Some(anim) = compiled.anims.get(anim_name) else {
        return false;
    };
    apply_astemir_anim(anim, sample.age_sec, sample.weight, sample.ctx, p);
    true
}

/// Applies a named player animation clip from `assets/<ns>/animations/<rel>.{astemiranim,json}`.
#[allow(clippy::too_many_arguments)]
pub fn apply_player_anim(
    namespace: &str,
    relative_path: &str,
    anim_name: &str,
    age_sec: f32,
    weight: f32,
    mirror: bool,
    exclude_legs: bool,
    ctx: &MolangContext,
    p: &mut Poses,
) -> bool {
    let Some(anims) = load_player_anims(namespace, relative_path, None) else {
        return false;
    };
    let Some(anim) = anims.get(anim_name) else {
        return false;
    };
    apply_player_astemir_anim(anim, age_sec, weight, mirror, exclude_legs, ctx, p);
    true
}

/// Applies a named player animation clip directly from `source`.
#[allow(clippy::too_many_arguments)]
pub fn apply_player_anim_from_source(
    source: &ResourceSource,
    namespace: &str,
    relative_path: &str,
    anim_name: &str,
    age_sec: f32,
    weight: f32,
    mirror: bool,
    exclude_legs: bool,
    ctx: &MolangContext,
    p: &mut Poses,
) -> bool {
    let Some(anims) =
        load_player_anims_from_source_opt(Some(source), namespace, relative_path, None)
    else {
        return false;
    };
    let Some(anim) = anims.get(anim_name) else {
        return false;
    };
    apply_player_astemir_anim(anim, age_sec, weight, mirror, exclude_legs, ctx, p);
    true
}

// ============================================================================
// Generic 3D Attachable Registry & Pose Evaluation (M1_3 F2.2)
// ============================================================================

/// Which hand slot(s) an attachable occupies and how bones map to hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachableMode {
    /// Single-slot item attached to whichever hand holds it.
    SingleHand { mirror_left: bool },
    /// Dual-hand attachable (e.g. `therimoss_claws`):
    /// - 1P main-hand draws `main_bone` + `fp_off_bone` (hiding `off_bone`).
    /// - 1P offhand draws `fp_off_bone` (hiding `main_bone` + `off_bone`).
    /// - 3P draws `main_bone` on main/right arm and `off_bone` on off/left arm (hiding `fp_off_bone`).
    DualHand {
        main_bone: &'static str,
        off_bone: &'static str,
        fp_off_bone: &'static str,
    },
}

/// Animation clip names for an attachable's own model and optional player `.astemiranim`.
#[derive(Clone, Debug, Default)]
pub struct AttachableAnims {
    pub fp_hold: &'static str,
    pub fp_use: Option<&'static str>,
    pub fp_release: Option<&'static str>,
    pub fp_attack: &'static [&'static str],
    pub fp_spin: Option<&'static str>,
    pub tp_hold: &'static str,
    pub tp_use: Option<&'static str>,
    pub tp_release: Option<&'static str>,
    pub player_anim_asset: Option<&'static str>,
    pub player_use: Option<&'static str>,
    pub player_release: Option<&'static str>,
    pub player_attack: &'static [&'static str],
    pub player_spin: Option<&'static str>,
    pub player_slide: Option<&'static str>,
}

/// Active timed action kind for an attachable clip (`ActionState` in AstemirLib).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachableActionKind {
    #[default]
    None,
    Attack,
    Spin,
    Release,
}

/// Dynamic context passed when resolving attachable animation state and visibility.
#[derive(Clone, Copy, Debug, Default)]
pub struct AttachableCtx<'a> {
    pub item_id: &'a str,
    pub off_hand: bool,
    pub left_arm: bool,
    pub first_person: bool,
    pub age_sec: f32,
    pub swing: f32,
    pub swing_variant: u8,
    pub using: bool,
    pub ticks_used: f32,
    pub use_duration: f32,
    pub action_timer_sec: f32,
    pub action_kind: AttachableActionKind,
    pub sliding: bool,
    pub sneaking: bool,
    pub head_pitch: f32,
    pub head_yaw: f32,
}

pub struct AttachableSpec {
    pub id: &'static str,
    pub items: Vec<(&'static str, &'static str)>,
    pub emissive_sprite: Option<&'static str>,
    /// AstemirLib `PostRenderType.MODEL_UNLIT` + `BloomPass` on `emissive_sprite` (e.g. `ScorchingHornAttachable`).
    pub bloom_pass: bool,
    pub model_asset: &'static str,
    pub mode: AttachableMode,
    pub anims: AttachableAnims,
    pub fp_offset: [f32; 3],
    pub fp_rotation: [f32; 3],
    pub tp_offset: [f32; 3],
    pub tp_rotation: [f32; 3],
    pub suppress_fp_vanilla_motion: bool,
    pub hides_other_hand_on_use: bool,
    pub pose_hook: Option<fn(&AttachableCtx<'_>, &mut Poses)>,
}

#[derive(Default)]
struct AttachableRegistry {
    specs: Vec<Arc<AttachableSpec>>,
    by_item: HashMap<&'static str, (Arc<AttachableSpec>, &'static str)>,
    defaults_seeded: bool,
}

static ATTACHABLES: OnceLock<RwLock<AttachableRegistry>> = OnceLock::new();

fn attachable_registry() -> &'static RwLock<AttachableRegistry> {
    ATTACHABLES.get_or_init(|| RwLock::new(AttachableRegistry::default()))
}

fn insert_attachable_locked(reg: &mut AttachableRegistry, spec: AttachableSpec) {
    let arc = Arc::new(spec);
    if let Some(pos) = reg.specs.iter().position(|s| s.id == arc.id) {
        let old = reg.specs.remove(pos);
        for (item_id, _) in &old.items {
            reg.by_item.remove(item_id);
        }
    }
    for &(item_id, sprite) in &arc.items {
        reg.by_item.insert(item_id, (arc.clone(), sprite));
    }
    reg.specs.push(arc);
}

/// Seeds built-in default attachables (`ec_ad:therimoss_claws`) lazily once.
pub fn ensure_default_attachables() {
    {
        let guard = attachable_registry()
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if guard.defaults_seeded {
            return;
        }
    }
    let mut guard = attachable_registry()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.defaults_seeded {
        return;
    }
    guard.defaults_seeded = true;
    let therimoss_claws = AttachableSpec {
        id: "ec_ad:therimoss_claws",
        items: vec![
            (
                "ec_ad:theri_claw_copper",
                "ec_ad:attachable/theri_claw_copper",
            ),
            ("ec_ad:theri_claw_iron", "ec_ad:attachable/theri_claw_iron"),
            ("ec_ad:theri_claw_gold", "ec_ad:attachable/theri_claw_gold"),
            (
                "ec_ad:theri_claw_diamond",
                "ec_ad:attachable/theri_claw_diamond",
            ),
            (
                "ec_ad:theri_claw_netherite",
                "ec_ad:attachable/theri_claw_netherite",
            ),
        ],
        emissive_sprite: None,
        bloom_pass: false,
        model_asset: "ec_ad:models/attachable/therimoss_claws",
        mode: AttachableMode::DualHand {
            main_bone: "main_hand_theri_claws",
            off_bone: "off_hand_theri_claws",
            fp_off_bone: "off_hand_first_person",
        },
        anims: AttachableAnims {
            fp_hold: "hold_first_person",
            fp_use: None,
            fp_release: None,
            fp_attack: &["attack_first_person"],
            fp_spin: None,
            tp_hold: "hold_third_person",
            tp_use: None,
            tp_release: None,
            player_anim_asset: Some("ec_ad:animations/player/attachable/therimoss_claws"),
            player_use: None,
            player_release: None,
            player_attack: &["theri_claws.attack_third_person"],
            player_spin: None,
            player_slide: Some("theri_claws.slide_third_person"),
        },
        fp_offset: [0.0, 0.0, 0.0],
        fp_rotation: [0.0, 0.0, 0.0],
        tp_offset: [0.0, 0.55, 0.0],
        tp_rotation: [0.0, 0.0, 0.0],
        suppress_fp_vanilla_motion: true,
        hides_other_hand_on_use: false,
        pose_hook: None,
    };
    if !guard.specs.iter().any(|s| s.id == therimoss_claws.id) {
        insert_attachable_locked(&mut guard, therimoss_claws);
    }
    let extra_attachables = [
        AttachableSpec {
            id: "ec_ad:chorus_scythe",
            items: vec![("ec_ad:chorus_scythe", "ec_ad:attachable/chorus_scythe")],
            emissive_sprite: None,
            bloom_pass: false,
            model_asset: "ec_ad:models/attachable/chorus_scythe",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "hold_first_person",
                fp_use: None,
                fp_release: None,
                fp_attack: &["attack_1_first_person", "attack_2_first_person"],
                fp_spin: Some("spin_first_person"),
                tp_hold: "hold_third_person",
                tp_use: None,
                tp_release: None,
                player_anim_asset: Some("ec_ad:animations/player/attachable/chorus_scythe"),
                player_use: None,
                player_release: None,
                player_attack: &["chorus_scythe.attack_1", "chorus_scythe.attack_2"],
                player_spin: Some("chorus_scythe.spin"),
                player_slide: None,
            },
            fp_offset: [0.0, 0.0, 0.0],
            fp_rotation: [0.0, 0.0, 0.0],
            tp_offset: [0.0, 0.5, 0.0],
            tp_rotation: [0.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: true,
            hides_other_hand_on_use: false,
            pose_hook: None,
        },
        AttachableSpec {
            id: "ec_ad:lush_mace",
            items: vec![("ec_ad:lush_mace", "ec_ad:attachable/lushsaur_mace")],
            emissive_sprite: None,
            bloom_pass: false,
            model_asset: "ec_ad:models/attachable/lushsaur_mace",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "hold_first_person",
                fp_use: None,
                fp_release: None,
                fp_attack: &["attack_first_person"],
                fp_spin: Some("spin_first_person"),
                tp_hold: "hold_third_person",
                tp_use: None,
                tp_release: None,
                player_anim_asset: Some("ec_ad:animations/player/attachable/lushsaur_mace"),
                player_use: None,
                player_release: None,
                player_attack: &["lushsaur_mace.attack"],
                player_spin: Some("lushsaur_mace.spin"),
                player_slide: None,
            },
            // `lushsaur_mace.json` has `rightItem` without Bedrock `binding` (`pivot = [0, 6, 0]`):
            // `-1.5` blocks (`-24px`) cancels `Model$Root`'s `+24px` offset in 1P, and `-0.5` puts
            // its `y = 1.125` grip exactly at the player's fist (`+0.625`) in 3P.
            fp_offset: [0.0, -1.5, 0.0],
            fp_rotation: [0.0, 0.0, 0.0],
            tp_offset: [0.0, -0.5, 0.0],
            tp_rotation: [0.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: true,
            hides_other_hand_on_use: false,
            pose_hook: None,
        },
        AttachableSpec {
            id: "ec_ad:rib_bow",
            items: vec![("ec_ad:rib_bow", "ec_ad:attachable/rib_bow")],
            emissive_sprite: None,
            bloom_pass: false,
            model_asset: "ec_ad:models/attachable/rib_bow",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "hold_first_person",
                fp_use: Some("charge_first_person"),
                fp_release: Some("release_first_person"),
                fp_attack: &[],
                fp_spin: None,
                tp_hold: "hold_third_person",
                tp_use: Some("charge_third_person"),
                tp_release: None,
                player_anim_asset: Some("ec_ad:animations/player/attachable/rib_bow"),
                player_use: Some("rib_bow.charge"),
                player_release: Some("rib_bow.release"),
                player_attack: &[],
                player_spin: None,
                player_slide: None,
            },
            fp_offset: [0.0, 0.0, 0.0],
            fp_rotation: [0.0, 0.0, 0.0],
            tp_offset: [0.0, 0.5, 0.0],
            tp_rotation: [0.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: true,
            hides_other_hand_on_use: true,
            pose_hook: None,
        },
        AttachableSpec {
            id: "ec_ad:scorching_horn",
            items: vec![("ec_ad:scorching_horn", "ec_ad:attachable/scorching_horn")],
            emissive_sprite: Some("ec_ad:attachable/glow"),
            bloom_pass: true,
            model_asset: "ec_ad:models/attachable/scorching_horn",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "hold_first_person",
                fp_use: Some("use_first_person"),
                fp_release: None,
                fp_attack: &[],
                fp_spin: None,
                tp_hold: "hold_third_person",
                tp_use: Some("use_third_person"),
                tp_release: None,
                player_anim_asset: Some("ec_ad:animations/player/attachable/scorching_horn"),
                player_use: Some("scorching_horn.blow_third_person"),
                player_release: None,
                player_attack: &[],
                player_spin: None,
                player_slide: None,
            },
            fp_offset: [0.0, 0.0, 0.0],
            fp_rotation: [0.0, 0.0, 0.0],
            tp_offset: [0.0, 0.5, 0.0],
            tp_rotation: [0.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: true,
            hides_other_hand_on_use: false,
            pose_hook: Some(scorching_horn_pose_hook),
        },
        AttachableSpec {
            id: "ec_ad:sculk_bow",
            items: vec![("ec_ad:sculk_bow", "ec_ad:attachable/sculk_bow")],
            emissive_sprite: None,
            bloom_pass: false,
            model_asset: "ec_ad:models/attachable/sculk_bow",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "first_person_hold",
                fp_use: Some("first_person_charge"),
                fp_release: Some("first_person_release"),
                fp_attack: &[],
                fp_spin: None,
                tp_hold: "third_person_hold",
                tp_use: Some("third_person_charge"),
                tp_release: Some("third_person_release"),
                player_anim_asset: Some("ec_ad:animations/player/attachable/sculk_bow"),
                player_use: Some("sculk_bow.charge"),
                player_release: Some("sculk_bow.release"),
                player_attack: &[],
                player_spin: None,
                player_slide: None,
            },
            fp_offset: [0.0, 0.0, 0.0],
            fp_rotation: [0.0, 0.0, 0.0],
            tp_offset: [0.0, 0.5, 0.0],
            tp_rotation: [0.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: true,
            hides_other_hand_on_use: true,
            pose_hook: None,
        },
    ];
    for spec in extra_attachables {
        if !guard.specs.iter().any(|s| s.id == spec.id) {
            insert_attachable_locked(&mut guard, spec);
        }
    }
}

/// Exact Java `ScorchingHornAttachable.shouldShowRings` + `Modifier.Translate.y(-0.2f)`:
/// rings are visible only while blowing the horn past tick 10 (`getTicksUsingItem() > 10`),
/// with a `-0.2` block (`+3.2px` in Mojang `+Y DOWN` ModelPart coords) Y translation in 1P.
fn scorching_horn_pose_hook(ctx: &AttachableCtx<'_>, poses: &mut Poses) {
    let show_rings = ctx.using && ctx.ticks_used > 10.0;
    poses.visible("rings", show_rings);
    if show_rings && ctx.first_person {
        poses.get("rings")[1] += 3.2;
    }
}

/// Exact AstemirLib Re first-person attachable transform in camera space (`ItemInHandRenderer.renderPlayerArm`
/// + `PlayerRenderer.renderHand`: `player_arm_pose` followed by `rightArm`/`leftArm` pivot `(-/+5/16, +2/16, 0)`
/// and outward `zRot = +/-0.1` rad). All `hold_first_person` / `attack_*` / `charge_*` / `use_*` keyframes in
/// `ec_ad/models/attachable/*.json` are authored in this exact arm space.
pub fn attachable_first_person_pose(
    spec: &AttachableSpec,
    left: bool,
    eff_height: f32,
    eff_attack: f32,
) -> glam::Mat4 {
    let offset_and_rot = glam::Mat4::from_translation(glam::Vec3::from_array(spec.fp_offset))
        * glam::Mat4::from_rotation_y(spec.fp_rotation[1].to_radians())
        * glam::Mat4::from_rotation_x(spec.fp_rotation[0].to_radians())
        * glam::Mat4::from_rotation_z(spec.fp_rotation[2].to_radians());
    match spec.mode {
        AttachableMode::DualHand { .. } => {
            // `TheriClawsAttachable`: `disableMirroring()` in Java — the model's
            // `hold_first_person` already places both main and offhand claws symmetrically
            // in the right-arm frame (`player_arm_pose(false, ...)`).
            crate::first_person::player_arm_pose(false, eff_height, eff_attack)
                * glam::Mat4::from_translation(glam::Vec3::new(-5.0 / 16.0, 2.0 / 16.0, 0.0))
                * glam::Mat4::from_rotation_z(0.1)
                * offset_and_rot
        }
        AttachableMode::SingleHand { mirror_left } => {
            let arm_sign = if left { -1.0 } else { 1.0 };
            let mut m = crate::first_person::player_arm_pose(left, eff_height, eff_attack)
                * glam::Mat4::from_translation(glam::Vec3::new(
                    -arm_sign * 5.0 / 16.0,
                    2.0 / 16.0,
                    0.0,
                ))
                * glam::Mat4::from_rotation_z(arm_sign * 0.1);
            if left && mirror_left {
                // `player_arm_pose(true) * T(+5/16, +2/16, 0) * Rz(-0.1) * S(-1, 1, 1)` equals
                // `S(-1, 1, 1) * player_arm_pose(false) * T(-5/16, +2/16, 0) * Rz(+0.1)` —
                // exact camera-space X mirror for left-handed / offhand SingleHand attachables.
                m *= glam::Mat4::from_scale(glam::Vec3::new(-1.0, 1.0, 1.0));
            }
            m * offset_and_rot
        }
    }
}

/// Encodes `(AttachableActionKind, ticks)` into `MobExtra.ints[7]` for 3P rendering.
pub fn encode_attachable_action(kind: AttachableActionKind, ticks: u16) -> i32 {
    let clamped = i32::from(ticks.min(999));
    match kind {
        AttachableActionKind::Attack => 1000 + clamped,
        AttachableActionKind::Spin => 2000 + clamped,
        AttachableActionKind::Release => 3000 + clamped,
        AttachableActionKind::None => 100 + clamped.min(99),
    }
}

/// Decodes `(action_timer_sec, AttachableActionKind)` from `MobExtra.ints[7]`.
pub fn decode_attachable_action(raw: i32, partial: f32) -> (f32, AttachableActionKind) {
    if raw >= 3000 {
        (
            (((raw - 3000) as f32 + partial) / 20.0).max(0.001),
            AttachableActionKind::Release,
        )
    } else if raw >= 2000 {
        (
            (((raw - 2000) as f32 + partial) / 20.0).max(0.001),
            AttachableActionKind::Spin,
        )
    } else if raw >= 1000 {
        (
            (((raw - 1000) as f32 + partial) / 20.0).max(0.001),
            AttachableActionKind::Attack,
        )
    } else if raw >= 100 {
        (
            (((raw - 100) as f32 + partial) / 20.0).max(0.001),
            AttachableActionKind::None,
        )
    } else {
        (0.0, AttachableActionKind::None)
    }
}

/// Registers or replaces an `AttachableSpec` by `spec.id`.
pub fn register_attachable(spec: AttachableSpec) {
    ensure_default_attachables();
    let mut guard = attachable_registry()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    insert_attachable_locked(&mut guard, spec);
}

/// Looks up an attachable specification and atlas sprite key by item ID.
pub fn lookup_attachable(item_id: &str) -> Option<(Arc<AttachableSpec>, &'static str)> {
    ensure_default_attachables();
    let guard = attachable_registry()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    guard
        .by_item
        .get(item_id)
        .map(|(spec, sprite)| (spec.clone(), *sprite))
}

fn load_attachable_compiled(spec: &AttachableSpec) -> Option<Arc<CompiledAstemir>> {
    let (ns, rel) = split_asset_key(spec.model_asset, "models/");
    let fallback = match (ns, rel) {
        ("ec_ad", "attachable/therimoss_claws") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/therimoss_claws.json"
        )),
        ("ec_ad", "attachable/chorus_scythe") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/chorus_scythe.json"
        )),
        ("ec_ad", "attachable/lushsaur_mace") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/lushsaur_mace.json"
        )),
        ("ec_ad", "attachable/rib_bow") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/rib_bow.json"
        )),
        ("ec_ad", "attachable/scorching_horn") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/scorching_horn.json"
        )),
        ("ec_ad", "attachable/sculk_bow") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/sculk_bow.json"
        )),
        _ => None,
    };
    load_compiled_model(ns, rel, fallback)
}

/// Resolves the compiled `Part` tree for an attachable using the synced `ResourceSource`
/// (with embedded fallback for `therimoss_claws`).
pub fn attachable_model(spec: &AttachableSpec) -> Option<Arc<Part>> {
    load_attachable_compiled(spec).map(|c| c.part.clone())
}

fn apply_attachable_default_visibility(compiled: &CompiledAstemir, poses: &mut Poses) {
    for bone in &compiled.default_hidden_bones {
        poses.visible(bone, false);
    }
}

fn molang_ctx_from_attachable(ctx: &AttachableCtx<'_>) -> MolangContext {
    MolangContext {
        anim_time: ctx.age_sec,
        life_time: ctx.age_sec,
        target_x_rotation: ctx.head_pitch,
        target_y_rotation: ctx.head_yaw,
        is_sneaking: if ctx.sneaking { 1.0 } else { 0.0 },
        lerp_yaw: 0.0,
    }
}

fn mirror_attachable_poses_left(model: &Part, poses: &mut Poses) {
    fn walk(part: &Part, is_root: bool, poses: &mut Poses) {
        if !is_root {
            let p = poses.get(&part.name);
            p[0] = -p[0];
            p[4] = -p[4];
            p[5] = -p[5];
        }
        for c in &part.children {
            walk(c, false, poses);
        }
    }
    walk(model, true, poses);
}

/// Poses an attachable model for first-person rendering.
pub fn pose_attachable_first_person(
    spec: &AttachableSpec,
    ctx: &AttachableCtx<'_>,
    poses: &mut Poses,
) {
    let Some(compiled) = load_attachable_compiled(spec) else {
        return;
    };
    apply_attachable_default_visibility(&compiled, poses);
    let mctx = molang_ctx_from_attachable(ctx);

    // `ItemUseEvaluator.of` in AstemirLib advances in real seconds (`ticks_used / 20.0`), clamped
    // to clip length via `anim_eval_time` (bows have `use_duration = 72000`, never divide by it!).
    let clip_and_time: Option<(&str, f32)> = if ctx.action_timer_sec > 0.0
        && matches!(
            ctx.action_kind,
            AttachableActionKind::Spin | AttachableActionKind::None
        )
        && let Some(spin) = spec.anims.fp_spin
        && compiled.anims.contains_key(spin)
    {
        Some((spin, ctx.action_timer_sec))
    } else if ctx.action_timer_sec > 0.0
        && ctx.action_kind == AttachableActionKind::Attack
        && !spec.anims.fp_attack.is_empty()
    {
        let clip = spec.anims.fp_attack[(ctx.swing_variant as usize) % spec.anims.fp_attack.len()];
        compiled
            .anims
            .contains_key(clip)
            .then_some((clip, ctx.action_timer_sec))
    } else if ctx.using
        && let Some(use_clip) = spec.anims.fp_use
        && compiled.anims.contains_key(use_clip)
    {
        Some((use_clip, (ctx.ticks_used / 20.0).max(0.0)))
    } else if ctx.action_timer_sec > 0.0
        && matches!(
            ctx.action_kind,
            AttachableActionKind::Release | AttachableActionKind::None
        )
        && let Some(rel) = spec.anims.fp_release
        && compiled.anims.contains_key(rel)
    {
        Some((rel, ctx.action_timer_sec))
    } else if ctx.swing > 0.0 && !spec.anims.fp_attack.is_empty() {
        let clip = spec.anims.fp_attack[(ctx.swing_variant as usize) % spec.anims.fp_attack.len()];
        compiled
            .anims
            .get(clip)
            .map(|a| (clip, ctx.swing * a.length))
    } else {
        None
    };

    if let Some((clip, time)) = clip_and_time
        && let Some(anim) = compiled.anims.get(clip)
    {
        apply_astemir_anim(anim, time, 1.0, &mctx, poses);
    } else if let Some(hold) = compiled.anims.get(spec.anims.fp_hold) {
        apply_astemir_anim(hold, ctx.age_sec, 1.0, &mctx, poses);
    }

    match spec.mode {
        AttachableMode::DualHand {
            main_bone,
            off_bone,
            fp_off_bone,
        } => {
            poses.visible(off_bone, false);
            if ctx.off_hand {
                poses.visible(main_bone, false);
                poses.visible(fp_off_bone, true);
            }
        }
        AttachableMode::SingleHand { .. } => {
            // 1P view-X mirroring is applied by the hand transform in frame_geometry.rs.
        }
    }

    if let Some(hook) = spec.pose_hook {
        hook(ctx, poses);
    }
}

/// Poses an attachable model for third-person rendering.
/// For `DualHand`, pass `draw_off_arm_for_dual = false` for the main arm and `true` for the off arm.
pub fn pose_attachable_third_person(
    spec: &AttachableSpec,
    ctx: &AttachableCtx<'_>,
    draw_off_arm_for_dual: bool,
    poses: &mut Poses,
) {
    let Some(compiled) = load_attachable_compiled(spec) else {
        return;
    };
    apply_attachable_default_visibility(&compiled, poses);
    let mctx = molang_ctx_from_attachable(ctx);

    let clip_and_time: Option<(&str, f32)> = if ctx.using
        && let Some(use_clip) = spec.anims.tp_use
        && compiled.anims.contains_key(use_clip)
    {
        Some((use_clip, (ctx.ticks_used / 20.0).max(0.0)))
    } else if ctx.action_timer_sec > 0.0
        && matches!(
            ctx.action_kind,
            AttachableActionKind::Release | AttachableActionKind::None
        )
        && let Some(rel) = spec.anims.tp_release
        && compiled.anims.contains_key(rel)
    {
        Some((rel, ctx.action_timer_sec))
    } else {
        None
    };

    if let Some((clip, time)) = clip_and_time
        && let Some(anim) = compiled.anims.get(clip)
    {
        apply_astemir_anim(anim, time, 1.0, &mctx, poses);
    } else if let Some(hold) = compiled.anims.get(spec.anims.tp_hold) {
        apply_astemir_anim(hold, ctx.age_sec, 1.0, &mctx, poses);
    }

    match spec.mode {
        AttachableMode::DualHand {
            main_bone,
            off_bone,
            fp_off_bone,
        } => {
            poses.visible(fp_off_bone, false);
            if draw_off_arm_for_dual {
                poses.visible(main_bone, false);
                poses.visible(off_bone, true);
            } else {
                poses.visible(off_bone, false);
                poses.visible(main_bone, true);
            }
        }
        AttachableMode::SingleHand { mirror_left } => {
            if mirror_left && ctx.left_arm {
                mirror_attachable_poses_left(&compiled.part, poses);
            }
        }
    }

    if let Some(hook) = spec.pose_hook {
        hook(ctx, poses);
    }
}

fn load_player_attachable_anims(
    spec: &AttachableSpec,
) -> Option<Arc<HashMap<String, AstemirAnim>>> {
    let asset = spec.anims.player_anim_asset?;
    let (ns, rel) = split_asset_key(asset, "animations/");
    let fallback = match (ns, rel) {
        ("ec_ad", "player/attachable/therimoss_claws") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/therimoss_claws.astemiranim"
        )),
        ("ec_ad", "player/attachable/chorus_scythe") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/chorus_scythe.astemiranim"
        )),
        ("ec_ad", "player/attachable/lushsaur_mace") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/lushsaur_mace.astemiranim"
        )),
        ("ec_ad", "player/attachable/rib_bow") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/rib_bow.astemiranim"
        )),
        ("ec_ad", "player/attachable/scorching_horn") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/scorching_horn.astemiranim"
        )),
        ("ec_ad", "player/attachable/sculk_bow") => Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/sculk_bow.astemiranim"
        )),
        _ => None,
    };
    load_player_anims(ns, rel, fallback)
}

/// Applies third-person player attachable animations (`animations/player/attachable/*.astemiranim`)
/// for both local and remote players. Fast-paths out immediately if neither hand holds a registered
/// attachable.
pub fn anim_player_attachables(m: &Mob, s: &State, p: &mut Poses) {
    let main_spec = m.extra.main_hand_id().and_then(lookup_attachable);
    let off_spec = m.extra.off_hand_id().and_then(lookup_attachable);
    if main_spec.is_none() && off_spec.is_none() {
        return;
    }

    let age_sec = s.age / 20.0;
    let mctx = MolangContext {
        anim_time: age_sec,
        life_time: age_sec,
        target_x_rotation: s.x_rot,
        target_y_rotation: s.y_rot,
        is_sneaking: if m.extra.crouching { 1.0 } else { 0.0 },
        lerp_yaw: 0.0,
    };

    let main_dual_id = main_spec
        .as_ref()
        .filter(|(spec, _)| matches!(spec.mode, AttachableMode::DualHand { .. }))
        .map(|(spec, _)| spec.id);
    let mut applied_slides: Vec<(&'static str, &'static str)> = Vec::new();
    let swing_right = m.extra.swing_right_arm.unwrap_or(!m.main_arm_left());

    for (off_hand, maybe_entry) in [(false, main_spec), (true, off_spec)] {
        let Some((spec, _)) = maybe_entry else {
            continue;
        };
        if off_hand
            && matches!(spec.mode, AttachableMode::DualHand { .. })
            && main_dual_id == Some(spec.id)
        {
            continue;
        }
        let Some(anims) = load_player_attachable_anims(&spec) else {
            continue;
        };
        let left_arm = off_hand != m.main_arm_left();
        let mirror = match spec.mode {
            AttachableMode::SingleHand { mirror_left } => mirror_left && left_arm,
            AttachableMode::DualHand { .. } => false,
        };
        let using_this = m.extra.using_item > 0 && m.extra.using_off_hand == off_hand;
        let swing_this = s.swing > 0.0 && (swing_right != left_arm);
        let (action_timer_sec, action_kind) = decode_attachable_action(m.extra.ints[7], s.partial);
        let sliding = m.extra.ints[7] == 2
            || (m.extra.crouching
                && !m.extra.passenger
                && (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z) > 0.01);

        if action_timer_sec > 0.0
            && matches!(
                action_kind,
                AttachableActionKind::Spin | AttachableActionKind::None
            )
            && let Some(spin_clip) = spec.anims.player_spin
            && let Some(anim) = anims.get(spin_clip)
        {
            apply_player_astemir_anim(anim, action_timer_sec, 1.0, mirror, true, &mctx, p);
        } else if action_timer_sec > 0.0
            && action_kind == AttachableActionKind::Attack
            && !spec.anims.player_attack.is_empty()
            && let Some(anim) = anims.get(spec.anims.player_attack[0])
        {
            apply_player_astemir_anim(anim, action_timer_sec, 1.0, mirror, true, &mctx, p);
        } else if using_this
            && let Some(use_clip) = spec.anims.player_use
            && let Some(anim) = anims.get(use_clip)
        {
            let time = (m.extra.using_item as f32 / 20.0).max(0.0);
            apply_player_astemir_anim(anim, time, 1.0, mirror, true, &mctx, p);
        } else if action_timer_sec > 0.0
            && matches!(
                action_kind,
                AttachableActionKind::Release | AttachableActionKind::None
            )
            && let Some(rel_clip) = spec.anims.player_release
            && let Some(anim) = anims.get(rel_clip)
        {
            apply_player_astemir_anim(anim, action_timer_sec, 1.0, mirror, true, &mctx, p);
        } else if swing_this && !spec.anims.player_attack.is_empty() {
            let clip = spec.anims.player_attack[0];
            if let Some(anim) = anims.get(clip) {
                let time = if anim.length > 0.0 {
                    s.swing * anim.length
                } else {
                    age_sec
                };
                apply_player_astemir_anim(anim, time, 1.0, mirror, true, &mctx, p);
            }
        } else if sliding
            && let Some(slide_clip) = spec.anims.player_slide
            && let Some(anim_asset) = spec.anims.player_anim_asset
            && !applied_slides.contains(&(anim_asset, slide_clip))
            && let Some(anim) = anims.get(slide_clip)
        {
            applied_slides.push((anim_asset, slide_clip));
            apply_player_astemir_anim(anim, age_sec, 0.3, mirror, true, &mctx, p);
        }
    }
}

/// Applies Archie's Dinosaurs `player/riding/<dino>.astemiranim` onto a riding player's `Poses`.
/// `m.extra.ints[6]` encodes `(dino_id << 4) | state`:
/// - `dino_id == 0`: `therimoss` (backward-compatible with raw `1..=12` values)
/// - `dino_id == 1`: `lushsaur`
/// - `dino_id == 2`: `obsidiceratops`
/// - `dino_id == 3`: `coralosaur`
/// - `dino_id == 4`: `chorusoatl`
pub fn anim_player_therimoss(m: &Mob, s: &State, p: &mut Poses) {
    let packed = m.extra.ints[6];
    let dino_id = (packed >> 4) & 0xF;
    let state = packed & 0xF;
    let (asset_path, fallback, anim_name, idle_name) = match dino_id {
        1 => (
            "player/riding/lushsaur",
            include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/lushsaur.astemiranim"
            ),
            match state {
                2 => "lushsaur.walk",
                3 => "lushsaur.run",
                7 => "lushsaur.attack1_trigger",
                8 => "lushsaur.death",
                9 => "lushsaur.roar",
                10 => "lushsaur.eat",
                _ => "lushsaur.idle",
            },
            "lushsaur.idle",
        ),
        2 => (
            "player/riding/obsidiceratops",
            include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/obsidiceratops.astemiranim"
            ),
            match state {
                2 => "obsidiceratops.walk",
                3 => "obsidiceratops.run",
                7 => "obsidiceratops.attack1_trigger",
                8 => "obsidiceratops.death",
                9 => "obsidiceratops.charge",
                10 => "obsidiceratops.eat",
                _ => "obsidiceratops.idle",
            },
            "obsidiceratops.idle",
        ),
        3 => (
            "player/riding/coralosaur",
            include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/coralosaur.astemiranim"
            ),
            match state {
                2 | 3 => "coralosaur.swim",
                7 => "coralosaur.bite_trigger",
                8 => "coralosaur.death",
                9 => "coralosaur.special",
                _ => "coralosaur.idle",
            },
            "coralosaur.idle",
        ),
        4 => (
            "player/riding/chorusoatl",
            include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/chorusoatl.astemiranim"
            ),
            match state {
                2 => "chorusoatl.walk",
                3 | 5 => "chorusoatl.fly1",
                6 => "chorusoatl.fly_idle",
                7 => "chorusoatl.attack1_trigger",
                8 => "chorusoatl.death_ground",
                9 => "chorusoatl.scream",
                _ => "chorusoatl.idle",
            },
            "chorusoatl.idle",
        ),
        _ => (
            "player/riding/therimoss",
            include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/riding/therimoss.astemiranim"
            ),
            match state {
                2 => "therimoss.walk",
                3 => "therimoss.run",
                4 => "therimoss.climb_up",
                5 => "therimoss.jump",
                6 => "therimoss.fall_idle",
                7 => "therimoss.melee_trigger",
                8 => "therimoss.death",
                9 => "therimoss.beak",
                10 => "therimoss.throw_trigger",
                11 => "therimoss.climb_down",
                12 => "therimoss.climb_idle",
                13 => "therimoss_player.eat",
                _ => "therimoss.idle",
            },
            "therimoss.idle",
        ),
    };
    let Some(anims) = load_player_anims("ec_ad", asset_path, Some(fallback)) else {
        return;
    };
    // Clear vanilla humanoid riding offsets so Astemir's riding pose drives torso/limbs cleanly.
    for part in ["body", "right_arm", "left_arm", "right_leg", "left_leg"] {
        let pose = p.get(part);
        pose[3] = 0.0;
        pose[4] = 0.0;
        pose[5] = 0.0;
    }
    let ctx = MolangContext {
        anim_time: s.age / 20.0,
        life_time: s.age / 20.0,
        target_x_rotation: s.x_rot,
        target_y_rotation: s.y_rot,
        is_sneaking: if m.extra.crouching { 1.0 } else { 0.0 },
        lerp_yaw: 0.0,
    };
    if let Some(anim) = anims.get(anim_name).or_else(|| anims.get(idle_name)) {
        apply_player_astemir_anim(anim, s.age / 20.0, 1.0, false, false, &ctx, p);
    }
}

/// Applies Archie's Dinosaurs `player/attachable/therimoss_claws.astemiranim` onto a player's `Poses`.
pub fn anim_player_theri_claws(m: &Mob, s: &State, p: &mut Poses) {
    let fallback = include_str!(
        "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/animations/player/attachable/therimoss_claws.astemiranim"
    );
    let Some(anims) =
        load_player_anims("ec_ad", "player/attachable/therimoss_claws", Some(fallback))
    else {
        return;
    };
    let ctx = MolangContext {
        anim_time: s.age / 20.0,
        life_time: s.age / 20.0,
        target_x_rotation: s.x_rot,
        target_y_rotation: s.y_rot,
        is_sneaking: if m.extra.crouching { 1.0 } else { 0.0 },
        lerp_yaw: 0.0,
    };
    match m.extra.ints[7] {
        1 => {
            if let Some(anim) = anims.get("theri_claws.attack_third_person") {
                let time = if s.swing > 0.0 {
                    s.swing * anim.length
                } else {
                    s.age / 20.0
                };
                apply_player_astemir_anim(anim, time, 1.0, false, true, &ctx, p);
            }
        }
        2 => {
            if let Some(anim) = anims.get("theri_claws.slide_third_person") {
                apply_player_astemir_anim(anim, s.age / 20.0, 0.3, false, true, &ctx, p);
            }
        }
        _ => {}
    }
}

fn apply_astemir_bone_modifier(
    p: &mut Poses,
    bone: &str,
    rot_deg: [f32; 3],
    trans_blocks: [f32; 3],
) {
    let pose = p.get(bone);
    pose[0] -= trans_blocks[0] * 16.0;
    pose[1] -= trans_blocks[1] * 16.0;
    pose[2] += trans_blocks[2] * 16.0;
    pose[3] -= rot_deg[0].to_radians();
    pose[4] -= rot_deg[1].to_radians();
    pose[5] += rot_deg[2].to_radians();
}

/// Exact procedural sit modifier from `ArchieClient.makeSitAnimation`.
fn make_sit_animation_archie(p: &mut Poses) {
    apply_astemir_bone_modifier(p, "root", [0.0, 0.0, 0.0], [0.0, -0.25, 0.0]);
    apply_astemir_bone_modifier(p, "LeftLeg", [65.0, 15.0, 0.0], [0.0, 0.0, 0.0]);
    apply_astemir_bone_modifier(p, "RightLeg", [65.0, -15.0, 0.0], [0.0, 0.0, 0.0]);
}

/// Exact procedural sit modifier from `ObsidiceratopsClient.makeSitAnimation`.
fn make_sit_animation_obsidiceratops(p: &mut Poses) {
    apply_astemir_bone_modifier(p, "body", [5.0, 0.0, 0.0], [0.0, -1.0, 0.0]);
    for bone in ["left_leg1", "left_leg2"] {
        apply_astemir_bone_modifier(p, bone, [30.0, 0.0, -75.0], [0.0, -0.7, 0.0]);
    }
    for bone in ["right_leg1", "right_leg2"] {
        apply_astemir_bone_modifier(p, bone, [30.0, 0.0, 75.0], [0.0, -0.7, 0.0]);
    }
}

/// Exact procedural sit modifier from `ChorusoatlClient.makeSitAnimation`.
fn make_sit_animation_chorusoatl(p: &mut Poses) {
    apply_astemir_bone_modifier(p, "body", [-22.0, 0.0, 0.0], [0.0, -0.5, 0.0]);
    apply_astemir_bone_modifier(p, "neck1", [22.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    for bone in ["leg1", "leg2"] {
        apply_astemir_bone_modifier(p, bone, [42.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    }
    for bone in ["kee1", "kee2"] {
        apply_astemir_bone_modifier(p, bone, [-40.0, 0.0, 0.0], [0.0, 0.0, 0.0]);
    }
    apply_astemir_bone_modifier(p, "wing1", [0.0, -30.0, 0.0], [0.0, 0.0, 0.0]);
    apply_astemir_bone_modifier(p, "wing2", [0.0, 30.0, 0.0], [0.0, 0.0, 0.0]);
}

fn hide_state_bones(m: &Mob, compiled: &CompiledAstemir, p: &mut Poses) {
    for bone in &compiled.default_hidden_bones {
        p.visible(bone, false);
    }
    p.visible("vfx", false);
    if !m.extra.saddled() {
        for bone in [
            "saddle",
            "saddle_seat",
            "saddle_head",
            "saddle_body",
            "saddle_neck1",
            "saddle_neck2",
            "bandage",
            "bandage_neck",
            "snaffle",
            "bone3",
            "harness",
            "harness_top",
            "harness_leash",
            "storages",
        ] {
            p.visible(bone, false);
        }
    }
    match m.kind.id.as_str() {
        "ec_ad:lushsaur" => {
            if m.extra.flag {
                for bone in ["moss", "moss1", "moss2"] {
                    p.visible(bone, false);
                }
            }
            if m.extra.flag2 {
                p.visible("mase", false);
            }
        }
        "ec_ad:coralosaur" => {
            // Exact `CoralosaurClient.setupAnimations`: eyebrow visible only when unsaddled.
            p.visible("eyebrow", !m.extra.saddled());
            if m.extra.flag {
                for bone in [
                    "head_red_coral",
                    "head_purple_coral",
                    "t_coral1",
                    "t_coral2",
                    "b_coral1",
                    "b_coral2",
                    "b_coral3",
                    "b_flat_coral1",
                    "b_flat_coral2",
                    "b_flat_coral3",
                    "b_flat_coral4",
                    "b_flat_coral5",
                    "b_flat_coral6",
                    "b_flat_coral7",
                ] {
                    p.visible(bone, false);
                }
            }
            let mask = if m.extra.saddled() {
                m.extra.ints[2]
            } else {
                0
            };
            for (i, bone) in [
                "storage1", "storage2", "storage3", "storage4", "storage5", "storage6", "storage7",
                "storage8",
            ]
            .into_iter()
            .enumerate()
            {
                if (mask & (1 << i)) == 0 {
                    p.visible(bone, false);
                }
            }
        }
        "ec_ad:obsidiceratops" => {
            for bone in ["gold_spear1", "gold_spear2", "gold_spear3", "gold_spear4"] {
                p.visible(bone, false);
            }
        }
        "ec_ad:sculksaur" => {
            // Exact 6-bit wart-group bitmask (`SculksaurEntity.DATA_WARTS`): bit `g` set = group popped.
            let popped_mask = m.extra.ints[2] & 0x3F;
            const WART_GROUPS: [&[&str]; 6] = [
                &["wart1", "wart2", "wart3"],
                &["wart4", "wart5"],
                &["wart6", "wart7"],
                &["wart8", "wart9", "wart10"],
                &["wart11", "wart12"],
                &["wart13", "wart14"],
            ];
            for (g, group) in WART_GROUPS.iter().enumerate() {
                if (popped_mask & (1 << g)) != 0 {
                    for bone in *group {
                        p.visible(bone, false);
                    }
                }
            }
        }
        _ => {}
    }
}

fn mob_molang_ctx(m: &Mob, s: &State) -> MolangContext {
    MolangContext {
        anim_time: s.age / 20.0,
        life_time: s.age / 20.0,
        target_x_rotation: s.x_rot,
        target_y_rotation: s.y_rot,
        is_sneaking: if m.extra.crouching { 1.0 } else { 0.0 },
        lerp_yaw: 0.0,
    }
}

/// Shared synced state & one-shot action protocol for Archie's Dinosaurs (`ec_ad:*`).
///
/// - `m.extra.ints[0]`: persistent behavioral state enum (`0..=15`)
/// - `m.extra.ints[2]`: species-specific counter (claw tier / 8-slot Coralosaur bitmask / Obsidiceratops lava / Sculksaur warts)
/// - `m.extra.ints[3]`: packed one-shot action `(action_id:8 | tick:10 | duration:10 | seq:3)`
pub mod ec_ad_anim {
    // Persistent behavioral states (`m.extra.ints[0]`).
    pub const STATE_IDLE: i32 = 0;

    // Lushsaur (`LushsaurState`)
    pub const LUSH_CHARGING: i32 = 1;
    pub const LUSH_SITTING: i32 = 2;
    pub const LUSH_BURIED: i32 = 3;

    // Therimoss (`TherimossState`)
    pub const THERI_FALLING: i32 = 1;
    pub const THERI_CLIMBING: i32 = 2;
    pub const THERI_SITTING: i32 = 3;

    // Obsidiceratops (`ObsidiceratopsState`)
    pub const OBSIDI_CHARGING: i32 = 1;
    pub const OBSIDI_SITTING: i32 = 2;

    // Coralosaur (`CoralosaurState`)
    pub const CORAL_CHARGING: i32 = 1;
    pub const CORAL_SITTING: i32 = 2;
    pub const CORAL_BURIED: i32 = 3;

    // Chorusoatl (`ChorusoatlState`)
    pub const CHORUS_FLYING: i32 = 1;
    pub const CHORUS_FALLING_DEAD: i32 = 2;
    pub const CHORUS_SITTING: i32 = 3;

    // Sculkraptor
    pub const RAPTOR_SNIFFING: i32 = 1;
    pub const RAPTOR_FLEEING: i32 = 2;
    pub const RAPTOR_ALERT: i32 = 3;

    // Sculksaur
    pub const SCULK_EMERGING: i32 = 1;
    pub const SCULK_CHASING: i32 = 2;
    pub const SCULK_LISTENING: i32 = 3;

    // Archie
    pub const ARCHIE_LISTENING: i32 = 1;
    pub const ARCHIE_SNEAKING: i32 = 2;
    pub const ARCHIE_DENYING: i32 = 3;

    // One-shot Action IDs packed in `m.extra.ints[3]`.
    pub const ACT_NONE: u8 = 0;

    // Lushsaur actions (all 17 clips)
    pub const LUSH_DOWN: u8 = 1;
    pub const LUSH_UP: u8 = 2;
    pub const LUSH_BURY: u8 = 3;
    pub const LUSH_EMERGE: u8 = 4;
    pub const LUSH_EAT: u8 = 5;
    pub const LUSH_ROAR: u8 = 6;
    pub const LUSH_RUN_ATTACK: u8 = 7;
    pub const LUSH_ATTACK1: u8 = 8;
    pub const LUSH_ATTACK2: u8 = 9;
    pub const LUSH_ATTACK3: u8 = 10;
    pub const LUSH_ATTACK4: u8 = 11;

    // Therimoss actions (all 20 clips)
    pub const THERI_DOWN: u8 = 1;
    pub const THERI_UP: u8 = 2;
    pub const THERI_CLIMB_START: u8 = 3;
    pub const THERI_CLIMB_STOP: u8 = 4;
    pub const THERI_CLIMB_FINISH: u8 = 5;
    pub const THERI_EAT: u8 = 6;
    pub const THERI_JUMP: u8 = 7;
    pub const THERI_LAND: u8 = 8;
    pub const THERI_ATTACK1: u8 = 9;
    pub const THERI_ATTACK2: u8 = 10;
    pub const THERI_ATTACK3: u8 = 11;

    // Obsidiceratops actions (all 12 clips)
    pub const OBSIDI_EAT: u8 = 1;
    pub const OBSIDI_AGRO: u8 = 2;
    pub const OBSIDI_ATTACK1: u8 = 3;
    pub const OBSIDI_ATTACK1_MOVE: u8 = 4;
    pub const OBSIDI_ATTACK2: u8 = 5;
    pub const OBSIDI_DRINK1: u8 = 6;
    pub const OBSIDI_DRINK2: u8 = 7;

    // Coralosaur actions (all 14 clips)
    pub const CORAL_WAKE: u8 = 1;
    pub const CORAL_CAMO: u8 = 2;
    pub const CORAL_BITE: u8 = 3;
    pub const CORAL_GRAB: u8 = 4;
    pub const CORAL_DRAG_DOWN: u8 = 5;
    pub const CORAL_BURY: u8 = 6;
    pub const CORAL_SPECIAL: u8 = 7;
    pub const CORAL_BUBBLES: u8 = 8;

    // Chorusoatl actions (all 18 clips)
    pub const CHORUS_SHAKE: u8 = 1;
    pub const CHORUS_SCREAM: u8 = 2;
    pub const CHORUS_ATTACK1: u8 = 3;
    pub const CHORUS_ATTACK2: u8 = 4;
    pub const CHORUS_ATTACK3: u8 = 5;
    pub const CHORUS_UP: u8 = 6;
    pub const CHORUS_LAND: u8 = 7;
    pub const CHORUS_FLY_ATTACK: u8 = 8;

    // Sculkraptor actions (all 8 clips)
    pub const RAPTOR_SNIFF: u8 = 1;
    pub const RAPTOR_BITE: u8 = 2;
    pub const RAPTOR_RANGED: u8 = 3;
    pub const RAPTOR_SCREAM: u8 = 4;

    // Sculksaur actions (all 14 clips)
    pub const SCULK_LISTEN: u8 = 1;
    pub const SCULK_ROAR: u8 = 2;
    pub const SCULK_ATTACK: u8 = 3;
    pub const SCULK_TAIL_ATTACK: u8 = 4;
    pub const SCULK_SPAWN: u8 = 5;
    pub const SCULK_EXPLOSION: u8 = 6;

    // Archie actions (all 11 clips)
    pub const ARCHIE_ATTACK: u8 = 1;
    pub const ARCHIE_HURT: u8 = 2;
    pub const ARCHIE_SWIM_TRANS: u8 = 3;

    #[inline]
    pub const fn pack_action(action_id: u8, tick: u16, duration: u16, seq: u8) -> i32 {
        (action_id as i32)
            | (((tick & 0x3FF) as i32) << 8)
            | (((duration & 0x3FF) as i32) << 18)
            | (((seq & 0x7) as i32) << 28)
    }

    #[inline]
    pub const fn unpack_action(raw: i32) -> (u8, u16, u16, u8) {
        let action_id = (raw & 0xFF) as u8;
        let tick = ((raw >> 8) & 0x3FF) as u16;
        let duration = ((raw >> 18) & 0x3FF) as u16;
        let seq = ((raw >> 28) & 0x7) as u8;
        (action_id, tick, duration, seq)
    }

    /// Network wire form of `ints[3]` omitting the per-tick clock so LAN sync only fires on start/end.
    #[inline]
    pub const fn wire_action(raw: i32) -> i32 {
        let (id, _, dur, seq) = unpack_action(raw);
        if id == 0 {
            0
        } else {
            (id as i32) | (((dur & 0x3FF) as i32) << 8) | (((seq & 0x7) as i32) << 18)
        }
    }

    #[inline]
    pub const fn decode_wire_action(wire: i32) -> (u8, u16, u8) {
        let id = (wire & 0xFF) as u8;
        let dur = ((wire >> 8) & 0x3FF) as u16;
        let seq = ((wire >> 18) & 0x7) as u8;
        (id, dur, seq)
    }

    #[inline]
    pub fn start_action(ints3: &mut i32, action_id: u8, duration: u16) {
        let (_, _, _, old_seq) = unpack_action(*ints3);
        let next_seq = old_seq.wrapping_add(1) & 0x7;
        *ints3 = pack_action(action_id, 0, duration.clamp(1, 1023), next_seq);
    }

    #[inline]
    pub fn active_action_id(ints3: i32) -> u8 {
        unpack_action(ints3).0
    }

    #[inline]
    pub fn tick_action(ints3: &mut i32, clear_on_end: bool) -> (u8, u16, u16) {
        let (id, tick, dur, seq) = unpack_action(*ints3);
        if id == 0 {
            return (0, 0, 0);
        }
        let next = tick.saturating_add(1);
        if next >= dur {
            if clear_on_end {
                *ints3 = 0;
            } else {
                *ints3 = pack_action(id, dur, dur, seq);
            }
            (id, dur, dur)
        } else {
            *ints3 = pack_action(id, next, dur, seq);
            (id, next, dur)
        }
    }
}

/// Smoothly crossfades an Astemir mob's idle clip into its walk/run clip, scaled by `scale`
/// so additive blending with a full-body one-shot action preserves total weight `<= 1.0`.
#[allow(clippy::too_many_arguments)]
fn apply_locomotion_weighted(
    compiled: &CompiledAstemir,
    idle_name: &str,
    walk_name: &str,
    run_name: Option<&str>,
    run_threshold: f32,
    force_run: bool,
    age_sec: f32,
    s: &State,
    scale: f32,
    ctx: &MolangContext,
    p: &mut Poses,
) {
    if scale <= 0.005 {
        return;
    }
    let walk_w = if s.speed > 0.02 {
        (s.speed * 4.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let idle_w = (1.0 - walk_w) * scale;
    let move_w = walk_w * scale;
    if idle_w > 0.01
        && let Some(anim) = compiled.anims.get(idle_name)
    {
        apply_astemir_anim(anim, age_sec, idle_w, ctx, p);
    }
    if move_w > 0.01 {
        // Babies' walk position is already tripled by `anim::walk_position` (vanilla
        // `WalkAnimationState.position`), so divide it back out before sampling clips.
        let walk_pos = (if s.baby { s.pos / 3.0 } else { s.pos }) * 0.12;
        // Smooth walk <-> run crossfade instead of a hard cut at `run_threshold`:
        // a hurt knockback changes `s.speed` abruptly and used to snap the clip.
        let run_w = match run_name {
            Some(rn) if compiled.anims.contains_key(rn) => {
                if force_run {
                    1.0
                } else {
                    ((s.speed - run_threshold) / 0.4 + 0.5).clamp(0.0, 1.0)
                }
            }
            _ => 0.0,
        };
        if run_w < 1.0
            && let Some(anim) = compiled
                .anims
                .get(walk_name)
                .or_else(|| compiled.anims.get(idle_name))
        {
            apply_astemir_anim(anim, walk_pos, move_w * (1.0 - run_w), ctx, p);
        }
        if run_w > 0.0
            && let Some(rn) = run_name
            && let Some(anim) = compiled.anims.get(rn)
        {
            apply_astemir_anim(anim, walk_pos, move_w * run_w, ctx, p);
        }
    }
}

/// Evaluates an active one-shot action from `m.extra.ints[3]`, returning `(action_id, eval_sec, weight)`.
fn sample_ec_ad_action(m: &Mob, s: &State) -> Option<(u8, f32, f32)> {
    let (id, tick, dur, _) = ec_ad_anim::unpack_action(m.extra.ints[3]);
    if id == 0 || dur == 0 {
        return None;
    }
    let t = ((tick as f32 + s.partial) / 20.0).max(0.0);
    let total = (dur as f32 / 20.0).max(0.1);
    let fade_in = (t / 0.12).clamp(0.0, 1.0);
    let fade_out = ((total - t) / 0.16).clamp(0.0, 1.0);
    let weight = fade_in.min(fade_out).clamp(0.0, 1.0);
    Some((id, t.min(total), weight))
}

/// Applies clamped look-at-target yaw/pitch distributed evenly across the bone chain
/// (so parent + child neck/head bones sum to 1× look angle instead of over-rotating).
fn apply_look_at(p: &mut Poses, s: &State, parts: &[&str]) {
    if parts.is_empty() {
        return;
    }
    let yaw = s.y_rot.clamp(-60.0, 60.0);
    let pitch = s.x_rot.clamp(-45.0, 45.0);
    super::face_target(p, yaw, pitch, 1.0, parts);
}

fn lushsaur_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/lushsaur_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/lushsaur_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/lushsaur",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/lushsaur.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn lushsaur_model(baby: bool) -> Arc<Part> {
    lushsaur_compiled(baby).part.clone()
}

pub fn anim_lushsaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = lushsaur_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::LUSH_DOWN => "down",
            ec_ad_anim::LUSH_UP => "up",
            ec_ad_anim::LUSH_BURY => "bury",
            ec_ad_anim::LUSH_EMERGE => "emerge",
            ec_ad_anim::LUSH_EAT => "eat",
            ec_ad_anim::LUSH_ROAR => "roar",
            ec_ad_anim::LUSH_RUN_ATTACK => "run_attack",
            ec_ad_anim::LUSH_ATTACK1 => "attack1",
            ec_ad_anim::LUSH_ATTACK2 => "attack2",
            ec_ad_anim::LUSH_ATTACK3 => "attack3",
            ec_ad_anim::LUSH_ATTACK4 => "attack4",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("attack1"))?;
        Some((id, anim, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);

    let state = m.extra.ints[0];
    if state == ec_ad_anim::LUSH_BURIED {
        if base_w > 0.01
            && let Some(anim) = compiled
                .anims
                .get("hide")
                .or_else(|| compiled.anims.get("rest"))
        {
            apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
        }
    } else if m.extra.sitting || state == ec_ad_anim::LUSH_SITTING {
        if base_w > 0.01
            && let Some(anim) = compiled
                .anims
                .get("rest")
                .or_else(|| compiled.anims.get("idle"))
        {
            apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
        }
    } else {
        let charging = state == ec_ad_anim::LUSH_CHARGING;
        apply_locomotion_weighted(
            &compiled,
            "idle",
            "walk",
            Some("run"),
            0.35,
            charging,
            age_sec,
            s,
            base_w,
            &ctx,
            p,
        );
    }

    let mut suppress_look = state == ec_ad_anim::LUSH_BURIED || m.extra.sitting;
    if let Some((id, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
        if matches!(
            id,
            ec_ad_anim::LUSH_BURY
                | ec_ad_anim::LUSH_EMERGE
                | ec_ad_anim::LUSH_DOWN
                | ec_ad_anim::LUSH_UP
                | ec_ad_anim::LUSH_EAT
                | ec_ad_anim::LUSH_ROAR
        ) {
            suppress_look = true;
        }
    } else {
        // Legacy AnimProgress fallback for unit tests/non-action triggers.
        let st = anim_progress(m);
        if st.attack > 0.0
            && let Some(anim) = compiled
                .anims
                .get("attack1")
                .or_else(|| compiled.anims.get("roar"))
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                &ctx,
                p,
            );
        }
    }

    if !suppress_look {
        if m.is_baby() {
            apply_look_at(p, s, &["head"]);
        } else {
            apply_look_at(p, s, &["head", "neck"]);
        }
    }
}

fn therimoss_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/therimoss_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/therimoss",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn therimoss_model(baby: bool) -> Arc<Part> {
    therimoss_compiled(baby).part.clone()
}

fn therimoss_projectile_compiled() -> Arc<CompiledAstemir> {
    load_compiled_model(
        "ec_ad",
        "entity/therimoss_projectile",
        Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/therimoss_projectile.json"
        )),
    )
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

/// 3D model for `ec_ad:therimoss_projectile`.
pub fn therimoss_projectile_model() -> Arc<Part> {
    therimoss_projectile_compiled().part.clone()
}

/// Applies the spinning `"thrown"` animation of `therimoss_projectile.json`.
pub fn anim_therimoss_projectile(age_sec: f32, p: &mut Poses) {
    let compiled = therimoss_projectile_compiled();
    if let Some(anim) = compiled.anims.get("thrown") {
        let ctx = MolangContext {
            anim_time: age_sec,
            life_time: age_sec,
            ..Default::default()
        };
        apply_astemir_anim(anim, age_sec, 1.0, &ctx, p);
    }
}

/// 3D attachable model for player-held `ec_ad:theri_claw_*` (`therimoss_claws.json`).
pub fn therimoss_claws_model() -> Arc<Part> {
    load_compiled_model(
        "ec_ad",
        "attachable/therimoss_claws",
        Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/attachable/therimoss_claws.json"
        )),
    )
    .map(|c| c.part.clone())
    .unwrap_or_else(|| Arc::new(empty_part()))
}

pub fn anim_therimoss(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = therimoss_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::THERI_DOWN => "down",
            ec_ad_anim::THERI_UP => "up",
            ec_ad_anim::THERI_CLIMB_START => "climb_start",
            ec_ad_anim::THERI_CLIMB_STOP => "climb_stop",
            ec_ad_anim::THERI_CLIMB_FINISH => "climb_finish",
            ec_ad_anim::THERI_EAT => "eat",
            ec_ad_anim::THERI_JUMP => "jump",
            ec_ad_anim::THERI_LAND => "land",
            ec_ad_anim::THERI_ATTACK1 => "attack1",
            ec_ad_anim::THERI_ATTACK2 => "attack2",
            ec_ad_anim::THERI_ATTACK3 => "attack3",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("attack1"))?;
        Some((id, anim, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    let state = m.extra.ints[0];

    if base_w > 0.01 {
        if m.extra.sitting || state == ec_ad_anim::THERI_SITTING {
            if let Some(anim) = compiled
                .anims
                .get("resting")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else if m.extra.flag2 || state == ec_ad_anim::THERI_CLIMBING {
            let climb_name = if m.velocity.y > 0.02 {
                "climb_up"
            } else if m.velocity.y < -0.02 {
                "climb_down"
            } else {
                "climb_idle"
            };
            if let Some(anim) = compiled
                .anims
                .get(climb_name)
                .or_else(|| compiled.anims.get("climb_idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else if !m.on_ground && m.velocity.y > 0.05 && m.hurt_time == 0 {
            if let Some(anim) = compiled
                .anims
                .get("jump")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else if ((!m.on_ground && m.velocity.y < -0.12) || state == ec_ad_anim::THERI_FALLING)
            && m.hurt_time == 0
        {
            if let Some(anim) = compiled
                .anims
                .get("fall_idle")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else {
            apply_locomotion_weighted(
                &compiled,
                "idle",
                "walk",
                Some("run"),
                0.35,
                false,
                age_sec,
                s,
                base_w,
                &ctx,
                p,
            );
        }
    }

    let mut suppress_look = m.extra.sitting;
    if let Some((id, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
        if matches!(
            id,
            ec_ad_anim::THERI_DOWN
                | ec_ad_anim::THERI_UP
                | ec_ad_anim::THERI_EAT
                | ec_ad_anim::THERI_CLIMB_FINISH
        ) {
            suppress_look = true;
        }
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0 {
            let action_key = match m.extra.ints[1] {
                2 => "attack2",
                3 => "attack3",
                4 => "eat",
                _ => "attack1",
            };
            if let Some(anim) = compiled
                .anims
                .get(action_key)
                .or_else(|| compiled.anims.get("attack1"))
            {
                apply_astemir_anim(
                    anim,
                    (5.0 - st.attack.min(5.0)) * 0.16,
                    (st.attack / 5.0).min(1.0),
                    &ctx,
                    p,
                );
            }
        }
    }

    if !suppress_look {
        apply_look_at(p, s, &["head", "neck1", "neck"]);
    }
}

fn archie_compiled() -> Arc<CompiledAstemir> {
    load_compiled_model(
        "ec_ad",
        "entity/archie",
        Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/archie.json"
        )),
    )
    .unwrap_or_else(|| {
        Arc::new(CompiledAstemir {
            part: Arc::new(empty_part()),
            anims: HashMap::new(),
            default_hidden_bones: Vec::new(),
        })
    })
}

pub fn archie_model() -> Arc<Part> {
    archie_compiled().part.clone()
}

pub fn anim_archie(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = archie_compiled();
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::ARCHIE_ATTACK => "attack",
            ec_ad_anim::ARCHIE_HURT => "hurt",
            ec_ad_anim::ARCHIE_SWIM_TRANS => "swim_idle_transition",
            _ => return None,
        };
        Some((compiled.anims.get(name)?, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);

    if base_w > 0.01 {
        if m.fluids.in_water {
            let clip = if s.speed > 0.05 { "swim" } else { "swim_idle" };
            if let Some(anim) = compiled
                .anims
                .get(clip)
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else if m.hurt_time > 0 && action_clip.is_none() {
            if let Some(anim) = compiled
                .anims
                .get("hurt")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(
                    anim,
                    ((10 - m.hurt_time.min(10)) as f32 + s.partial) / 20.0,
                    base_w,
                    &ctx,
                    p,
                );
            }
        } else if s.swing > 0.0 && action_clip.is_none() {
            if let Some(anim) = compiled
                .anims
                .get("attack")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, s.swing * anim.length, base_w, &ctx, p);
            }
        } else if m.extra.crouching || m.extra.ints[0] == ec_ad_anim::ARCHIE_SNEAKING {
            apply_locomotion_weighted(
                &compiled,
                "sneak_idle",
                "sneak_walk",
                None,
                1.0,
                false,
                age_sec,
                s,
                base_w,
                &ctx,
                p,
            );
        } else {
            apply_locomotion_weighted(
                &compiled,
                "idle",
                "walk",
                Some("run"),
                0.32,
                false,
                age_sec,
                s,
                base_w,
                &ctx,
                p,
            );
        }
    }

    if let Some((anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
    }

    if m.extra.sitting {
        make_sit_animation_archie(p);
    }

    if let Some(look) = compiled.anims.get("look_at_target") {
        apply_astemir_anim(look, 0.0, 1.0, &ctx, p);
    }
    apply_look_at(p, s, &["head"]);
}

fn sculkraptor_nest_compiled() -> Arc<CompiledAstemir> {
    load_compiled_model(
        "ec_ad",
        "entity/sculkraptor_nest",
        Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculkraptor_nest.json"
        )),
    )
    .unwrap_or_else(|| {
        Arc::new(CompiledAstemir {
            part: Arc::new(empty_part()),
            anims: HashMap::new(),
            default_hidden_bones: Vec::new(),
        })
    })
}

pub fn sculkraptor_nest_model() -> Arc<Part> {
    sculkraptor_nest_compiled().part.clone()
}

pub fn anim_sculkraptor_nest(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = sculkraptor_nest_compiled();
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);
    if m.extra.ints[0] > 0
        && let Some(anim) = compiled.anims.get("remove_eggs")
    {
        apply_astemir_anim(anim, anim.length, 1.0, &ctx, p);
    }
}

fn obsidiceratops_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/obsidiceratops_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/obsidiceratops_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/obsidiceratops",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/obsidiceratops.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn obsidiceratops_model(baby: bool) -> Arc<Part> {
    obsidiceratops_compiled(baby).part.clone()
}

pub fn anim_obsidiceratops(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = obsidiceratops_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let baby = m.is_baby();
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::OBSIDI_EAT => "eat",
            ec_ad_anim::OBSIDI_AGRO => "agro",
            ec_ad_anim::OBSIDI_ATTACK1 => "attack1",
            ec_ad_anim::OBSIDI_ATTACK1_MOVE => "attack1_move",
            ec_ad_anim::OBSIDI_ATTACK2 => {
                if baby {
                    "attack1"
                } else {
                    "attack2"
                }
            }
            ec_ad_anim::OBSIDI_DRINK1 => "drink1",
            ec_ad_anim::OBSIDI_DRINK2 => "drink2",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("attack1"))?;
        Some((id, anim, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    let state = m.extra.ints[0];
    let sitting = m.extra.sitting || state == ec_ad_anim::OBSIDI_SITTING;

    if base_w > 0.01 {
        if state == ec_ad_anim::OBSIDI_CHARGING
            && let Some(anim) = compiled.anims.get("charge")
        {
            apply_astemir_anim(anim, s.pos * 0.14 + age_sec * 0.4, base_w, &ctx, p);
        } else if sitting {
            if let Some(anim) = compiled.anims.get("idle") {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else {
            apply_locomotion_weighted(
                &compiled,
                "idle",
                "walk",
                Some("run"),
                0.32,
                false,
                age_sec,
                s,
                base_w,
                &ctx,
                p,
            );
        }
    }

    let mut suppress_look = false;
    if let Some((id, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
        if matches!(
            id,
            ec_ad_anim::OBSIDI_DRINK1
                | ec_ad_anim::OBSIDI_DRINK2
                | ec_ad_anim::OBSIDI_EAT
                | ec_ad_anim::OBSIDI_AGRO
        ) {
            suppress_look = true;
        }
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0
            && let Some(anim) = compiled.anims.get("attack1")
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                &ctx,
                p,
            );
        }
    }

    if sitting {
        make_sit_animation_obsidiceratops(p);
    }

    if !suppress_look {
        apply_look_at(p, s, &["head"]);
    }
}

fn sculkraptor_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/sculkraptor_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculkraptor_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/sculkraptor",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculkraptor.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn sculkraptor_model(baby: bool) -> Arc<Part> {
    sculkraptor_compiled(baby).part.clone()
}

pub fn anim_sculkraptor(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = sculkraptor_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("animation.ec_ad.sculkraptor.death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::RAPTOR_SNIFF => "animation.ec_ad.sculkraptor.sniff",
            ec_ad_anim::RAPTOR_BITE => "animation.ec_ad.sculkraptor.bite",
            ec_ad_anim::RAPTOR_RANGED => "animation.ec_ad.sculkraptor.ranged",
            ec_ad_anim::RAPTOR_SCREAM => "animation.ec_ad.sculkraptor.scream",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("animation.ec_ad.sculkraptor.bite"))?;
        Some((id, anim, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    let state = m.extra.ints[0];

    if base_w > 0.01 {
        if m.extra.sitting {
            if let Some(anim) = compiled
                .anims
                .get("animation.ec_ad.sculkraptor.idle")
                .or_else(|| compiled.anims.get("animation.ec_ad.sculkraptor.sniff"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else {
            let sprinting = matches!(state, ec_ad_anim::RAPTOR_FLEEING | ec_ad_anim::RAPTOR_ALERT);
            apply_locomotion_weighted(
                &compiled,
                "animation.ec_ad.sculkraptor.idle",
                "animation.ec_ad.sculkraptor.walk",
                Some("animation.ec_ad.sculkraptor.run"),
                0.28,
                sprinting,
                age_sec,
                s,
                base_w,
                &ctx,
                p,
            );
        }
    }

    if let Some((_, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0 {
            let atk_name = if st.attack > 6.0 {
                "animation.ec_ad.sculkraptor.scream"
            } else if st.attack > 3.0 {
                "animation.ec_ad.sculkraptor.ranged"
            } else {
                "animation.ec_ad.sculkraptor.bite"
            };
            if let Some(anim) = compiled
                .anims
                .get(atk_name)
                .or_else(|| compiled.anims.get("animation.ec_ad.sculkraptor.bite"))
            {
                apply_astemir_anim(
                    anim,
                    (5.0 - st.attack.min(5.0)) * 0.12,
                    (st.attack / 5.0).min(1.0),
                    &ctx,
                    p,
                );
            }
        }
    }

    apply_look_at(p, s, &["head", "neck"]);
}

fn sculksaur_compiled() -> Arc<CompiledAstemir> {
    load_compiled_model(
        "ec_ad",
        "entity/sculksaur",
        Some(include_str!(
            "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/sculksaur.json"
        )),
    )
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn sculksaur_model() -> Arc<Part> {
    sculksaur_compiled().part.clone()
}

pub fn anim_sculksaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = sculksaur_compiled();
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("animation.ec_ad.sculksaur.death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::SCULK_LISTEN => "animation.ec_ad.sculksaur.listen",
            ec_ad_anim::SCULK_ROAR => "animation.ec_ad.sculksaur.roar",
            ec_ad_anim::SCULK_ATTACK => "animation.ec_ad.sculksaur.attack",
            ec_ad_anim::SCULK_TAIL_ATTACK => "animation.ec_ad.sculksaur.tail_attack",
            ec_ad_anim::SCULK_SPAWN => "animation.ec_ad.sculksaur.spawn",
            ec_ad_anim::SCULK_EXPLOSION => "animation.ec_ad.sculksaur.explosion",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("animation.ec_ad.sculksaur.attack"))?;
        // Emergence (`spawn`) plays at full 1.0 weight without fade-in pop.
        let eff_w = if id == ec_ad_anim::SCULK_SPAWN {
            1.0
        } else {
            w
        };
        Some((id, anim, t, eff_w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    let state = m.extra.ints[0];
    let popped_warts = (m.extra.ints[2] & 0x3F).count_ones();
    let run_clip = match popped_warts {
        0 => "animation.ec_ad.sculksaur.run1",
        1..=3 => "animation.ec_ad.sculksaur.run2",
        _ => "animation.ec_ad.sculksaur.run3",
    };

    if base_w > 0.01 {
        apply_locomotion_weighted(
            &compiled,
            "animation.ec_ad.sculksaur.idle",
            "animation.ec_ad.sculksaur.walk",
            Some(run_clip),
            0.25,
            state == ec_ad_anim::SCULK_CHASING,
            age_sec,
            s,
            base_w,
            &ctx,
            p,
        );
    }

    let mut suppress_look = state == ec_ad_anim::SCULK_EMERGING;
    if let Some((id, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
        if matches!(
            id,
            ec_ad_anim::SCULK_SPAWN | ec_ad_anim::SCULK_ROAR | ec_ad_anim::SCULK_EXPLOSION
        ) {
            suppress_look = true;
        }
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0 {
            let atk_name = if st.attack > 7.0 {
                "animation.ec_ad.sculksaur.explosion"
            } else if st.attack > 4.0 {
                "animation.ec_ad.sculksaur.roar"
            } else {
                "animation.ec_ad.sculksaur.attack"
            };
            if let Some(anim) = compiled
                .anims
                .get(atk_name)
                .or_else(|| compiled.anims.get("animation.ec_ad.sculksaur.attack"))
            {
                apply_astemir_anim(
                    anim,
                    (5.0 - st.attack.min(5.0)) * 0.12,
                    (st.attack / 5.0).min(1.0),
                    &ctx,
                    p,
                );
            }
        }
    }

    // Persistent living sculk details: pulsing warts + twitching tendrils!
    if let Some(warts) = compiled.anims.get("animation.ec_ad.sculksaur.warts") {
        apply_astemir_anim(warts, age_sec, 1.0, &ctx, p);
    }
    if let Some(tendrils) = compiled.anims.get("animation.ec_ad.sculksaur.tendrils") {
        let tendril_w = if state == ec_ad_anim::SCULK_CHASING
            || state == ec_ad_anim::SCULK_LISTENING
            || popped_warts > 0
        {
            1.0
        } else {
            0.45
        };
        apply_astemir_anim(tendrils, age_sec, tendril_w, &ctx, p);
    }

    if !suppress_look {
        apply_look_at(p, s, &["head", "neck"]);
    }
}

fn coralosaur_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/coralosaur_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/coralosaur_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/coralosaur",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/coralosaur.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn coralosaur_model(baby: bool) -> Arc<Part> {
    coralosaur_compiled(baby).part.clone()
}

pub fn anim_coralosaur(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = coralosaur_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    if m.death_time > 0
        && let Some(anim) = compiled.anims.get("death")
    {
        apply_astemir_anim(anim, (m.death_time as f32 + s.partial) / 20.0, 1.0, &ctx, p);
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::CORAL_WAKE => "wake",
            ec_ad_anim::CORAL_CAMO => "camo",
            ec_ad_anim::CORAL_BITE => "bite",
            ec_ad_anim::CORAL_GRAB => "grab",
            ec_ad_anim::CORAL_DRAG_DOWN => "drag_down",
            ec_ad_anim::CORAL_BURY => "bury",
            ec_ad_anim::CORAL_SPECIAL => "special",
            ec_ad_anim::CORAL_BUBBLES => "breathable_bubbles",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("bite"))?;
        Some((id, anim, t, w))
    });
    let is_overlay_only = action_clip.is_some_and(|(id, _, _, _)| id == ec_ad_anim::CORAL_BUBBLES);
    let action_w = if is_overlay_only {
        0.0
    } else {
        action_clip.map_or(0.0, |(_, _, _, w)| w)
    };
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    let state = m.extra.ints[0];
    let asleep =
        m.extra.sitting || state == ec_ad_anim::CORAL_SITTING || state == ec_ad_anim::CORAL_BURIED;

    if base_w > 0.01 {
        if asleep {
            if let Some(anim) = compiled
                .anims
                .get("sleep")
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else {
            apply_locomotion_weighted(
                &compiled, "idle", "swim", None, 1.0, false, age_sec, s, base_w, &ctx, p,
            );
        }
    }

    if let Some((_, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0
            && let Some(anim) = compiled
                .anims
                .get("bite")
                .or_else(|| compiled.anims.get("grab"))
        {
            apply_astemir_anim(
                anim,
                (5.0 - st.attack.min(5.0)) * 0.12,
                (st.attack / 5.0).min(1.0),
                &ctx,
                p,
            );
        }
    }

    // Awake eye-opening & look-at-target additive clips from coralosaur.json.
    if !asleep {
        if let Some(open_eyes) = compiled.anims.get("open_eyes") {
            apply_astemir_anim(open_eyes, 0.0, 1.0, &ctx, p);
        }
        if let Some(look) = compiled.anims.get("look_at_target") {
            apply_astemir_anim(look, 0.0, 1.0, &ctx, p);
        }
        if !m.is_baby() {
            apply_look_at(p, s, &["head"]);
        }
    } else if m.fluids.in_water
        && (age_sec % 4.0) < 1.0
        && let Some(bub) = compiled.anims.get("breathable_bubbles")
    {
        apply_astemir_anim(bub, age_sec % 4.0, 1.0, &ctx, p);
    }
}

fn chorusoatl_compiled(baby: bool) -> Arc<CompiledAstemir> {
    if baby {
        load_compiled_model(
            "ec_ad",
            "entity/chorusoatl_baby",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/chorusoatl_baby.json"
            )),
        )
    } else {
        load_compiled_model(
            "ec_ad",
            "entity/chorusoatl",
            Some(include_str!(
                "../../../../../horizon-mods/archies_dinosaurs/assets/ec_ad/models/entity/chorusoatl.json"
            )),
        )
    }
    .unwrap_or_else(|| Arc::new(CompiledAstemir {
        part: Arc::new(empty_part()),
        anims: HashMap::new(),
        default_hidden_bones: Vec::new(),
    }))
}

pub fn chorusoatl_model(baby: bool) -> Arc<Part> {
    chorusoatl_compiled(baby).part.clone()
}

pub fn anim_chorusoatl(m: &Mob, s: &State, p: &mut Poses) {
    let compiled = chorusoatl_compiled(m.is_baby());
    let age_sec = s.age / 20.0;
    let ctx = mob_molang_ctx(m, s);
    hide_state_bones(m, &compiled, p);

    let state = m.extra.ints[0];
    if m.death_time > 0 {
        let dt = (m.death_time as f32 + s.partial) / 20.0;
        let clip = if state == ec_ad_anim::CHORUS_FALLING_DEAD || !m.on_ground {
            if !m.on_ground && dt > 3.5 {
                "death_air_fall_idle"
            } else if m.on_ground && state == ec_ad_anim::CHORUS_FALLING_DEAD {
                "death_air_ground_impact"
            } else {
                "death_air_initial"
            }
        } else {
            "death_ground"
        };
        if let Some(anim) = compiled
            .anims
            .get(clip)
            .or_else(|| compiled.anims.get("death_ground"))
        {
            apply_astemir_anim(anim, dt, 1.0, &ctx, p);
        }
        return;
    }

    let action = sample_ec_ad_action(m, s);
    let action_clip = action.and_then(|(id, t, w)| {
        let name = match id {
            ec_ad_anim::CHORUS_SHAKE => "shake",
            ec_ad_anim::CHORUS_SCREAM => "scream",
            ec_ad_anim::CHORUS_ATTACK1 => "attack1",
            ec_ad_anim::CHORUS_ATTACK2 => "attack2",
            ec_ad_anim::CHORUS_ATTACK3 => "attack3",
            ec_ad_anim::CHORUS_UP => "up",
            ec_ad_anim::CHORUS_LAND => "land",
            ec_ad_anim::CHORUS_FLY_ATTACK => "fly_attack",
            _ => return None,
        };
        let anim = compiled
            .anims
            .get(name)
            .or_else(|| compiled.anims.get("attack1"))?;
        Some((id, anim, t, w))
    });
    let action_w = action_clip.map_or(0.0, |(_, _, _, w)| w);
    let base_w = (1.0 - action_w).clamp(0.0, 1.0);
    // Exact `ChorusoatlClient`: follow synced flying state (`isFlying()`), never raw `!m.on_ground`.
    let flying = !m.extra.sitting && (m.extra.flag || state == ec_ad_anim::CHORUS_FLYING);

    if base_w > 0.01 {
        if flying {
            let horiz_spd =
                (m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z).sqrt() as f32;
            let fly_name = if s.speed > 0.12 || horiz_spd > 0.08 {
                if m.extra.flag2 && compiled.anims.contains_key("fly2") {
                    "fly2"
                } else {
                    "fly1"
                }
            } else {
                "fly_idle"
            };
            if let Some(anim) = compiled
                .anims
                .get(fly_name)
                .or_else(|| compiled.anims.get("fly1"))
                .or_else(|| compiled.anims.get("idle"))
            {
                apply_astemir_anim(anim, age_sec, base_w, &ctx, p);
            }
        } else {
            apply_locomotion_weighted(
                &compiled, "idle", "walk", None, 1.0, false, age_sec, s, base_w, &ctx, p,
            );
        }
    }

    if let Some((_, anim, t, w)) = action_clip {
        apply_astemir_anim(anim, t, w, &ctx, p);
    } else {
        let st = anim_progress(m);
        if st.attack > 0.0 {
            let atk_name = if flying && compiled.anims.contains_key("fly_attack") {
                "fly_attack"
            } else if st.attack > 6.0 && compiled.anims.contains_key("scream") {
                "scream"
            } else {
                "attack1"
            };
            if let Some(anim) = compiled
                .anims
                .get(atk_name)
                .or_else(|| compiled.anims.get("attack1"))
            {
                apply_astemir_anim(
                    anim,
                    (5.0 - st.attack.min(5.0)) * 0.12,
                    (st.attack / 5.0).min(1.0),
                    &ctx,
                    p,
                );
            }
        }
    }

    if m.extra.sitting {
        make_sit_animation_chorusoatl(p);
    }

    // Periodic ambient blink overlay.
    let blink_phase = (age_sec + (m.id as f32) * 0.73) % 6.5;
    if blink_phase < 2.48
        && let Some(blink) = compiled.anims.get("blink")
    {
        apply_astemir_anim(blink, blink_phase, 1.0, &ctx, p);
    }

    apply_look_at(p, s, &["head", "neck2", "neck1"]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_assets::resource_source::Resource;
    use std::collections::BTreeMap;

    static GLOBAL_SYNC_LOCK: Mutex<()> = Mutex::new(());

    fn make_astemirmodel_bytes(textures: &[(&str, &[u8])], json: &str) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(ASTEMIR_MAGIC);
        out.extend_from_slice(&(textures.len() as u32).to_le_bytes());
        for (name, data) in textures {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
        }
        out.extend_from_slice(&(json.len() as u32).to_le_bytes());
        out.extend_from_slice(json.as_bytes());
        out
    }

    #[test]
    fn all_ec_ad_astemir_models_and_anims_compile() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../horizon-mods/archies_dinosaurs/assets/ec_ad");
        for folder in ["models/entity", "models/attachable"] {
            let dir = base.join(folder);
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|s| s.to_str()) == Some("json") {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let compiled = try_compile_astemir(&src)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    assert_ne!(compiled.part.name, "empty");
                }
            }
        }
        for folder in ["animations/player/riding", "animations/player/attachable"] {
            let dir = base.join(folder);
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|s| s.to_str()) == Some("astemiranim") {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let anims = try_compile_player_anims(&src)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    assert!(!anims.is_empty(), "{}", path.display());
                }
            }
        }
    }

    #[test]
    fn synthetic_resource_source_loads_json_binary_egg_attachable_projectile_and_player_anims() {
        let entity_json = r#"{"texture_width":16,"texture_height":16,"bones":[{"name":"root","pivot":[0,0,0],"cubes":[{"origin":[0,0,0],"size":[2,2,2]}]}]}"#;
        let egg_astemir = make_astemirmodel_bytes(
            &[("egg.png", b"PNGDATA")],
            r#"{"texture_width":32,"texture_height":32,"bones":[{"name":"egg_root","pivot":[0,0,0],"cubes":[{"origin":[-2,0,-2],"size":[4,5,4]}]}]}"#,
        );
        let particle_only_egg_json = r#"{"textures":{"particle":"testmod:block/dino_egg"}}"#;
        let attachable_astemir = make_astemirmodel_bytes(
            &[],
            r#"{"texture_width":16,"texture_height":16,"bones":[{"name":"root","pivot":[0,0,0]},{"name":"ring","parent":"root","pivot":[0,0,0],"visible":false,"cubes":[{"origin":[0,0,0],"size":[1,1,1]}]}],"animations":[{"name":"use","length":1.0,"bones":{"ring":{"showing":[{"time":0,"value":0},{"time":0.5,"value":1}]}}}]}"#,
        );
        let proj_astemir = make_astemirmodel_bytes(
            &[],
            r#"{"texture_width":16,"texture_height":16,"bones":[{"name":"root","pivot":[0,0,0],"cubes":[{"origin":[-1,0,-1],"size":[2,2,2]}]}],"animations":{"idle":{"length":0,"loop":"loop","bones":{"root":{"rotation":[{"time":0,"value":[0,"q.anim_time * 360",0]}]}}}}}"#,
        );
        let player_anim = r#"[{"name":"ride.idle","length":0,"loop":"hold","bones":{"rightArm":{"rotation":[{"time":0,"value":[30,0,0]}]}}}]"#;

        let source = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/testmod/models/entity/dino.json".to_owned(),
                Resource::bytes(entity_json.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/models/block/dino_egg.astemirmodel".to_owned(),
                Resource::bytes(egg_astemir),
            ),
            (
                "assets/testmod/models/block/dino_egg.json".to_owned(),
                Resource::bytes(particle_only_egg_json.as_bytes().to_vec()),
            ),
            (
                "assets/testmod/models/attachable/horn.astemirmodel".to_owned(),
                Resource::bytes(attachable_astemir),
            ),
            (
                "assets/testmod/models/entity/spit.astemirmodel".to_owned(),
                Resource::bytes(proj_astemir),
            ),
            (
                "assets/testmod/animations/player/riding/dino.astemiranim".to_owned(),
                Resource::bytes(player_anim.as_bytes().to_vec()),
            ),
        ]));

        assert!(model_by_key_from_source(&source, "testmod", "entity/dino").is_some());
        // Binary .astemirmodel egg wins over particle-only dino_egg.json.
        let egg = model_by_key_from_source(&source, "testmod", "block/dino_egg").unwrap();
        assert_eq!(egg.name, "egg_root");
        // Particle-only JSON without .astemirmodel is rejected cleanly.
        let source_only_particle = ResourceSource::indexed(BTreeMap::from([(
            "assets/testmod/models/block/dino_egg.json".to_owned(),
            Resource::bytes(particle_only_egg_json.as_bytes().to_vec()),
        )]));
        assert!(
            model_by_key_from_source(&source_only_particle, "testmod", "block/dino_egg").is_none()
        );

        // Attachable visibility + showing track.
        let horn = model_by_key_from_source(&source, "testmod", "attachable/horn").unwrap();
        let mut poses = Poses::new(&horn);
        apply_default_visibility_from_source(&source, "testmod", "attachable/horn", &mut poses);
        assert!(poses.is_hidden_named("ring"));
        let ctx = MolangContext::default();
        assert!(apply_model_anim_from_source(
            &source,
            "testmod",
            "attachable/horn",
            "use",
            &AnimSampleParams {
                age_sec: 0.75,
                weight: 1.0,
                ctx: &ctx,
            },
            &mut poses,
        ));
        assert!(!poses.is_hidden_named("ring"));

        // Zero-length looping Molang projectile animation.
        let spit = model_by_key_from_source(&source, "testmod", "entity/spit").unwrap();
        let mut sposes = Poses::new(&spit);
        assert!(apply_model_anim_from_source(
            &source,
            "testmod",
            "entity/spit",
            "idle",
            &AnimSampleParams {
                age_sec: 0.25,
                weight: 1.0,
                ctx: &ctx,
            },
            &mut sposes,
        ));
        let yrot_deg = (-sposes.pose_of("root").unwrap()[4]).to_degrees();
        assert!((yrot_deg - 90.0).abs() < 1e-3, "got {yrot_deg}");

        // Player riding zero-length hold animation.
        let player_part = Part {
            name: "root".to_owned(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children: vec![Part {
                name: "right_arm".to_owned(),
                pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: Vec::new(),
                children: Vec::new(),
            }],
        };
        let mut pposes = Poses::new(&player_part);
        assert!(apply_player_anim_from_source(
            &source,
            "testmod",
            "player/riding/dino",
            "ride.idle",
            0.0,
            1.0,
            false,
            false,
            &ctx,
            &mut pposes,
        ));
        assert!((pposes.pose_of("right_arm").unwrap()[3] - (-30.0_f32.to_radians())).abs() < 1e-4);
    }

    #[test]
    fn sync_resource_source_invalidates_generations_and_handles_malformed_safely() {
        let _guard = GLOBAL_SYNC_LOCK.lock().unwrap();
        let src_a = ResourceSource::indexed(BTreeMap::from([(
            "assets/genmod/models/entity/box.json".to_owned(),
            Resource::bytes(
                br#"{"texture_width":16,"texture_height":16,"bones":[{"name":"root_a","pivot":[0,0,0]}]}"#
                    .to_vec(),
            ),
        )]));
        sync_resource_source(&src_a);
        assert_eq!(model_by_key("genmod", "entity/box").unwrap().name, "root_a");
        assert!(model_by_key("genmod", "entity/does_not_exist").is_none());

        let src_b = ResourceSource::indexed(BTreeMap::from([
            (
                "assets/genmod/models/entity/box.json".to_owned(),
                Resource::bytes(
                    br#"{"texture_width":16,"texture_height":16,"bones":[{"name":"root_b","pivot":[0,0,0]}]}"#
                        .to_vec(),
                ),
            ),
            (
                "assets/genmod/models/entity/bad.astemirmodel".to_owned(),
                Resource::bytes(b"ASTEMIR-MODEL-1\x99\x00\x00\x00".to_vec()),
            ),
        ]));
        sync_resource_source(&src_b);
        assert_eq!(model_by_key("genmod", "entity/box").unwrap().name, "root_b");
        assert!(model_by_key("genmod", "entity/bad").is_none());
        // Embedded fallbacks remain available even when synced to an unrelated source.
        assert_ne!(lushsaur_model(false).name, "empty");
        assert_ne!(therimoss_claws_model().name, "empty");
        assert_ne!(therimoss_projectile_model().name, "empty");
    }

    #[test]
    fn step_catmullrom_spring_pre_post_and_molang_curves() {
        let ctx = MolangContext {
            anim_time: 0.5,
            life_time: 2.0,
            target_x_rotation: 10.0,
            target_y_rotation: -30.0,
            is_sneaking: 1.0,
            lerp_yaw: 0.0,
        };
        // Step holds k[prev] across (0.0, 1.0) and snaps at 1.0.
        let step_kfs: Vec<AstemirKeyframe> = serde_json::from_str(
            r#"[{"time":0,"value":[0,360,0],"interpolation":"step"},{"time":1,"value":[0,0,0]}]"#,
        )
        .unwrap();
        assert_eq!(
            sample_keyframes(&step_kfs, 0.5, &ctx, None),
            [0.0, 360.0, 0.0]
        );
        assert_eq!(
            sample_keyframes(&step_kfs, 1.0, &ctx, None),
            [0.0, 0.0, 0.0]
        );

        // Catmull-Rom smooth interpolation differs from linear midpoint.
        let cat_kfs: Vec<AstemirKeyframe> = serde_json::from_str(
            r#"[{"time":0,"value":[0,0,0]},{"time":1,"value":[10,0,0],"interpolation":"catmullrom"},{"time":2,"value":[10,0,0],"interpolation":"catmullrom"},{"time":3,"value":[0,0,0]}]"#,
        )
        .unwrap();
        let mid = sample_keyframes(&cat_kfs, 1.5, &ctx, None)[0];
        assert!(
            mid > 10.5,
            "Catmull-Rom midpoint should overshoot flat plateau, got {mid}"
        );

        // Spring easing boundaries & oscillation.
        let spring = AstemirEasing::Spring {
            bounces: 6.5,
            damping: 5.0,
        };
        assert_eq!(spring.apply(0.0), 0.0);
        assert_eq!(spring.apply(1.0), 1.0);
        assert!(spring.apply(0.15) > 1.0 || spring.apply(0.25) != 0.25);

        // Discontinuous pre/post keyframes.
        let pre_post_kfs: Vec<AstemirKeyframe> = serde_json::from_str(
            r#"[{"time":0,"pre":[0,0,0],"post":[10,0,0]},{"time":1,"pre":[20,0,0],"post":[100,0,0]}]"#,
        )
        .unwrap();
        assert!((sample_keyframes(&pre_post_kfs, 0.5, &ctx, None)[0] - 15.0).abs() < 1e-5);

        // Molang expressions (degree trig, clamp, min/max, variables).
        let expr = |s: &str| AstemirExpr::from_json(&serde_json::Value::String(s.to_owned()));
        assert!((expr("q.anim_time * 360").eval(&ctx) - 180.0).abs() < 1e-4);
        assert!((expr("1 - math.sin(query.anim_time * 180) * 0.5").eval(&ctx) - 0.5).abs() < 1e-4);
        assert!(
            (expr(
                "math.clamp(query.target_y_rotation * 0.5 + query.target_x_rotation * 0.5, -20, 20)"
            )
            .eval(&ctx)
                - (-10.0))
                .abs()
                < 1e-4
        );
        assert!((expr("query.is_sneaking * 5").eval(&ctx) - 5.0).abs() < 1e-4);
    }

    #[test]
    fn attachable_registry_bone_visibility_and_player_mirroring() {
        ensure_default_attachables();
        let (spec, sprite) = lookup_attachable("ec_ad:theri_claw_diamond").unwrap();
        assert_eq!(spec.id, "ec_ad:therimoss_claws");
        assert_eq!(sprite, "ec_ad:attachable/theri_claw_diamond");
        assert!(spec.suppress_fp_vanilla_motion);

        let model = therimoss_claws_model();
        // 1P main hand: off_hand_theri_claws hidden, main_hand_theri_claws + off_hand_first_person visible.
        let mut fp_poses = Poses::new(&model);
        let fp_ctx = AttachableCtx {
            item_id: "ec_ad:theri_claw_diamond",
            first_person: true,
            ..Default::default()
        };
        pose_attachable_first_person(&spec, &fp_ctx, &mut fp_poses);
        assert!(fp_poses.is_hidden_named("off_hand_theri_claws"));
        assert!(!fp_poses.is_hidden_named("main_hand_theri_claws"));
        assert!(!fp_poses.is_hidden_named("off_hand_first_person"));

        // 3P main arm vs off arm visibility.
        let mut tp_main = Poses::new(&model);
        let tp_ctx = AttachableCtx {
            item_id: "ec_ad:theri_claw_diamond",
            first_person: false,
            ..Default::default()
        };
        pose_attachable_third_person(&spec, &tp_ctx, false, &mut tp_main);
        assert!(tp_main.is_hidden_named("off_hand_theri_claws"));
        assert!(tp_main.is_hidden_named("off_hand_first_person"));
        assert!(!tp_main.is_hidden_named("main_hand_theri_claws"));

        let mut tp_off = Poses::new(&model);
        pose_attachable_third_person(&spec, &tp_ctx, true, &mut tp_off);
        assert!(tp_off.is_hidden_named("main_hand_theri_claws"));
        assert!(tp_off.is_hidden_named("off_hand_first_person"));
        assert!(!tp_off.is_hidden_named("off_hand_theri_claws"));

        // Custom SingleHand registration & offhand mirroring in anim_player_attachables.
        // AstemirLib Blockbench rotation (+90 X = raise arm forward -> -90 deg in Mojang ModelPart space).
        let custom_anim = r#"[{"name":"custom.charge","length":1.0,"bones":{"rightArm":{"rotation":[{"time":0,"value":[90,10,0]}]},"leftLeg":{"rotation":[{"time":0,"value":[45,0,0]}]}}}]"#;
        let _guard = GLOBAL_SYNC_LOCK.lock().unwrap();
        let src = ResourceSource::indexed(BTreeMap::from([(
            "assets/testatt/animations/player/attachable/bow.astemiranim".to_owned(),
            Resource::bytes(custom_anim.as_bytes().to_vec()),
        )]));
        sync_resource_source(&src);
        register_attachable(AttachableSpec {
            id: "testatt:bow",
            items: vec![("testatt:bow", "testatt:attachable/bow")],
            emissive_sprite: None,
            bloom_pass: false,
            model_asset: "testatt:models/attachable/bow",
            mode: AttachableMode::SingleHand { mirror_left: true },
            anims: AttachableAnims {
                fp_hold: "hold_first_person",
                tp_hold: "hold_third_person",
                player_anim_asset: Some("testatt:animations/player/attachable/bow"),
                player_use: Some("custom.charge"),
                ..Default::default()
            },
            fp_offset: [0.0, 0.0, 0.0],
            fp_rotation: [0.0, 90.0, 0.0],
            tp_offset: [0.0, 0.55, 0.0],
            tp_rotation: [90.0, 0.0, 0.0],
            suppress_fp_vanilla_motion: false,
            hides_other_hand_on_use: true,
            pose_hook: None,
        });
        assert!(lookup_attachable("testatt:bow").is_some());

        let player_tree = Part {
            name: "root".to_owned(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children: ["right_arm", "left_arm", "right_leg", "left_leg"]
                .into_iter()
                .map(|n| Part {
                    name: n.to_owned(),
                    pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                    polygons: Vec::new(),
                    children: Vec::new(),
                })
                .collect(),
        };
        let mut pposes = Poses::new(&player_tree);
        assert!(apply_player_anim(
            "testatt",
            "player/attachable/bow",
            "custom.charge",
            0.0,
            1.0,
            true,
            true,
            &MolangContext::default(),
            &mut pposes,
        ));
        // Mirrored rightArm -> left_arm, Y rotation mirrored (+10 deg instead of -10 deg), leftLeg excluded!
        assert!((pposes.pose_of("left_arm").unwrap()[3] - (-90.0_f32.to_radians())).abs() < 1e-4);
        assert!((pposes.pose_of("left_arm").unwrap()[4] - 10.0_f32.to_radians()).abs() < 1e-4);
        assert_eq!(pposes.pose_of("left_leg").unwrap()[3], 0.0);
    }

    #[test]
    fn local_ec_ad_extracted_assets_sweep_if_present() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.local/archies-dinosaurs-java/extracted/assets/ec_ad");
        if !base.exists() {
            return;
        }
        let mut model_count = 0usize;
        for folder in ["models/entity", "models/block", "models/attachable"] {
            let dir = base.join(folder);
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|s| s.to_str()) == Some("astemirmodel") {
                    let bytes = std::fs::read(&path).unwrap();
                    let json = extract_astemir_json(&bytes)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    let compiled = try_compile_astemir(json)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    assert_ne!(compiled.part.name, "empty");
                    model_count += 1;
                }
            }
        }
        assert!(
            model_count >= 28,
            "expected 28+ .astemirmodel files, got {model_count}"
        );
        let mut anim_count = 0usize;
        for folder in ["animations/player/riding", "animations/player/attachable"] {
            let dir = base.join(folder);
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|s| s.to_str()) == Some("astemiranim") {
                    let src = std::fs::read_to_string(&path).unwrap();
                    let anims = try_compile_player_anims(&src)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    assert!(!anims.is_empty(), "{}", path.display());
                    anim_count += 1;
                }
            }
        }
        assert!(
            anim_count >= 11,
            "expected 11+ .astemiranim files, got {anim_count}"
        );
    }

    #[test]
    fn hidden_cubes_under_hidden_or_showing_bones_preserve_geometry_and_null_textures_skip() {
        // Simulates scorching_horn (bone+cube visible:false + showing) & rib_bow (parent arrow visible:false
        // -> child back visible:false + cube visible:false, plus face with explicit "texture": null vs omitted).
        let json = r#"{
            "texture_width": 32,
            "texture_height": 32,
            "bones": [
                {"name": "Model$Root", "pivot": [0, 0, 0]},
                {
                    "name": "arrow",
                    "parent": "Model$Root",
                    "pivot": [0, 0, 0],
                    "visible": false,
                    "cubes": []
                },
                {
                    "name": "back",
                    "parent": "arrow",
                    "pivot": [0, 0, 0],
                    "visible": false,
                    "cubes": [{
                        "origin": [0, 0, 0],
                        "size": [0, 4, 4],
                        "visible": false,
                        "faces": {
                            "east": {"uv": [0, 0, 4, 4]},
                            "west": {"uv": [0, 0, 0, 0], "texture": null},
                            "north": {"uv": [0, 0, 0, 0]}
                        }
                    }]
                },
                {
                    "name": "vis_bone_hidden_cube",
                    "parent": "Model$Root",
                    "pivot": [0, 0, 0],
                    "visible": true,
                    "cubes": [{
                        "origin": [0, 0, 0],
                        "size": [2, 2, 2],
                        "visible": false,
                        "faces": {
                            "north": {"uv": [0, 0, 2, 2]}
                        }
                    }]
                }
            ],
            "animations": {
                "charge": {
                    "length": 1.0,
                    "bones": {
                        "arrow": {"showing": [{"time": 0, "value": 1}]}
                    }
                }
            }
        }"#;
        let compiled = try_compile_astemir(json).unwrap();
        let arrow = compiled
            .part
            .children
            .iter()
            .find(|p| p.name == "arrow")
            .unwrap();
        let back = arrow.children.iter().find(|p| p.name == "back").unwrap();
        // Only the valid "east" face (omitted texture, non-zero UV) is kept; "west" (null texture) & "north" ([0,0,0,0]) are skipped.
        assert_eq!(back.polygons.len(), 1);
        assert!(compiled.default_hidden_bones.contains(&"arrow".to_owned()));
        assert!(!compiled.default_hidden_bones.contains(&"back".to_owned()));
        assert!(
            compiled
                .default_hidden_bones
                .contains(&"vis_bone_hidden_cube_c0".to_owned())
        );

        let mut poses = Poses::new(&compiled.part);
        for bone in &compiled.default_hidden_bones {
            poses.visible(bone, false);
        }
        assert!(poses.is_hidden_named("arrow"));
        assert!(poses.is_hidden_named("vis_bone_hidden_cube_c0"));
        apply_astemir_anim(
            compiled.anims.get("charge").unwrap(),
            0.0,
            1.0,
            &MolangContext::default(),
            &mut poses,
        );
        assert!(!poses.is_hidden_named("arrow"));
    }

    #[test]
    fn spring_easing_applies_only_to_outgoing_segment_and_is_smooth_at_one() {
        let ctx = MolangContext::default();
        // Mirrors lushsaur.astemirmodel :: attack3 tail1:
        // [0 -> 1]: flat 0 -> -32.5 (no easing on kf0 or kf1)
        // [1 -> 2]: -32.5 -> -35.0 (kf2 has Spring easing, which belongs to [2 -> 3], NOT [1 -> 2]!)
        // [2 -> 3]: -35.0 -> +22.5 (Spring easing applies here!)
        let kfs: Vec<AstemirKeyframe> = serde_json::from_str(
            r#"[
                {"time": 0.0, "value": [0, 0, 0]},
                {"time": 0.5, "value": [-32.5, 0, 0]},
                {"time": 1.0, "value": [-35.0, 0, 0], "easing": {"id": "spring", "bounces": 6.5, "damping": 5.0}},
                {"time": 2.0, "value": [22.5, 0, 0]}
            ]"#,
        )
        .unwrap();
        // Midpoint of incoming segment [0.5, 1.0] must be linear (-33.75), NOT spring-oscillating above -35!
        let incoming_mid = sample_keyframes(&kfs, 0.75, &ctx, None)[0];
        assert!(
            (incoming_mid - (-33.75)).abs() < 1e-4,
            "Spring easing must not bleed into incoming segment: got {incoming_mid}"
        );
        // Outgoing segment [1.0, 2.0] uses Spring easing (overshoots +22.5 early in segment).
        let outgoing_early = sample_keyframes(&kfs, 1.15, &ctx, None)[0];
        assert!(
            outgoing_early > 22.5,
            "Expected Spring overshoot on outgoing segment, got {outgoing_early}"
        );

        // Non-half-integer bounces should be continuous as a -> 1.0.
        let non_half = AstemirEasing::Spring {
            bounces: 4.0,
            damping: 2.0,
        };
        assert!((non_half.apply(0.9999) - non_half.apply(1.0)).abs() < 1e-3);
        assert_eq!(non_half.apply(1.0), 1.0);
    }

    #[test]
    fn molang_rejects_unclosed_parens_and_compiler_keeps_multiple_roots() {
        assert!(parse_molang("(1 + 2").is_none());
        assert!(parse_molang("math.sin(90").is_none());
        assert!(parse_molang("((1 + 2) * 3)").is_some());

        let multi_root = r#"{
            "texture_width": 16,
            "texture_height": 16,
            "bones": [
                {"name": "root_a", "pivot": [0, 0, 0], "cubes": [{"origin": [0, 0, 0], "size": [1, 1, 1]}]},
                {"name": "root_b", "pivot": [2, 0, 0], "cubes": [{"origin": [2, 0, 0], "size": [1, 1, 1]}]}
            ]
        }"#;
        let compiled = try_compile_astemir(multi_root).unwrap();
        assert_eq!(compiled.part.name, "Model$Root");
        let child_names: Vec<&str> = compiled
            .part
            .children
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(child_names, vec!["root_a", "root_b"]);
    }

    #[test]
    fn anim_player_attachables_does_not_double_apply_dual_hand_slide_or_attack() {
        let _guard = GLOBAL_SYNC_LOCK.lock().unwrap();
        ensure_default_attachables();
        // Verify DualHand in BOTH hands applies therimoss_claws slide/attack only once, not twice.
        let mut kind = crate::mobs::sensor_scan_tests::kind();
        Arc::make_mut(&mut kind).anim = crate::mobs::Anim::Humanoid { zombie_arms: false };
        let mut mob_both = Mob::new(1, kind.clone(), horizon_core::geometry::Vec3::ZERO, 0.0);
        mob_both.extra.set_slot_id(
            horizon_items::equipment::MAINHAND,
            Some("ec_ad:theri_claw_diamond".into()),
        );
        mob_both.extra.set_slot_id(
            horizon_items::equipment::OFFHAND,
            Some("ec_ad:theri_claw_diamond".into()),
        );
        mob_both.extra.ints[7] = 2; // sliding

        let mut mob_one = Mob::new(2, kind, horizon_core::geometry::Vec3::ZERO, 0.0);
        mob_one.extra.set_slot_id(
            horizon_items::equipment::MAINHAND,
            Some("ec_ad:theri_claw_diamond".into()),
        );
        mob_one.extra.ints[7] = 2; // sliding

        let player_tree = Part {
            name: "root".to_owned(),
            pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            polygons: Vec::new(),
            children: [
                "body",
                "head",
                "right_arm",
                "left_arm",
                "right_leg",
                "left_leg",
            ]
            .into_iter()
            .map(|n| Part {
                name: n.to_owned(),
                pose: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                polygons: Vec::new(),
                children: Vec::new(),
            })
            .collect(),
        };
        for swing in [0.0, 0.5] {
            let state = State {
                pos: 0.0,
                speed: 0.0,
                age: 10.0,
                y_rot: 0.0,
                x_rot: 0.0,
                swing,
                baby: false,
                partial: 0.0,
            };
            let mut poses_both = Poses::new(&player_tree);
            let mut poses_one = Poses::new(&player_tree);
            anim_player_attachables(&mob_both, &state, &mut poses_both);
            anim_player_attachables(&mob_one, &state, &mut poses_one);
            for part_name in ["body", "right_arm", "left_arm"] {
                assert_eq!(
                    poses_both.pose_of(part_name),
                    poses_one.pose_of(part_name),
                    "DualHand in both hands double-applied on {part_name} at swing={swing}"
                );
            }
        }
    }

    fn find_part<'a>(part: &'a Part, name: &str) -> Option<&'a Part> {
        if part.name == name {
            return Some(part);
        }
        for child in &part.children {
            if let Some(found) = find_part(child, name) {
                return Some(found);
            }
        }
        None
    }

    #[test]
    fn astemir_coordinate_space_uvs_and_rotations_match_mojang_exact() {
        // 1. Archie's head is a standard 8x8x8 humanoid head on a 64x128 sheet:
        //    its compiled vertices and all 6 face UVs must match Mojang's `add_box([0, 0], [8, 8, 8])`.
        let archie = archie_compiled();
        let head = find_part(&archie.part, "head").expect("archie head bone");
        assert!(head.polygons.len() >= 6);
        let mut expected = Vec::new();
        super::super::add_box(
            &mut expected,
            [64.0, 128.0],
            [-4.0, -8.0, -4.0],
            [8.0, 8.0, 8.0],
            [0.0, 0.0],
            0.0,
            false,
        );
        for face in 0..6 {
            let got = &head.polygons[face];
            let exp = &expected[face];
            assert_eq!(got.normal, exp.normal, "head face {face} normal");
            for v in 0..4 {
                for c in 0..5 {
                    assert!(
                        (got.vertices[v][c] - exp.vertices[v][c]).abs() < 1e-4,
                        "head face {face} vert {v} comp {c}: got {}, expected {}",
                        got.vertices[v][c],
                        exp.vertices[v][c]
                    );
                }
            }
        }
        // RightLeg pivot in Blockbench is (+1.9, 12, 0); in Mojang space it must be X = -1.9.
        let right_leg = find_part(&archie.part, "RightLeg").expect("archie RightLeg");
        assert!((right_leg.pose[0] - (-1.9)).abs() < 1e-3);

        // 2. Therimoss torso leans forward (-60 deg in Blockbench -> +60 deg Rx in Mojang space).
        let theri = therimoss_compiled(false);
        let body = find_part(&theri.part, "body").expect("therimoss body");
        assert!(
            (body.pose[3] - 60.0_f32.to_radians()).abs() < 1e-4,
            "therimoss body rx = {} deg",
            body.pose[3].to_degrees()
        );

        // 3. Obsidiceratops right flank spikes tilt upward (+22.5 deg in Blockbench -> +22.5 deg Rz).
        let obsi = obsidiceratops_compiled(false);
        let spike_r = find_part(&obsi.part, "spike_right1").expect("spike_right1");
        assert!(
            (spike_r.pose[5] - 22.5_f32.to_radians()).abs() < 1e-4,
            "spike_right1 rz = {} deg",
            spike_r.pose[5].to_degrees()
        );

        // 4. Lushsaur roar opens jaw downward (rot.x = -65 deg at t=0.7917 -> +65 deg Rx in Mojang).
        let lush = lushsaur_compiled(false);
        let mut poses = Poses::new(&lush.part);
        let roar = lush.anims.get("roar").expect("lushsaur roar anim");
        apply_astemir_anim(roar, 0.7917, 1.0, &MolangContext::default(), &mut poses);
        let jaw_rx = poses.pose_of("jaw").expect("lushsaur jaw")[3];
        assert!(
            (jaw_rx - 65.0_f32.to_radians()).abs() < 1e-2,
            "lushsaur roar must rotate jaw downward (+65 deg Rx in Mojang), got {} deg",
            jaw_rx.to_degrees()
        );
    }

    #[test]
    fn astemir_locators_compile_as_zero_cube_child_parts() {
        let json = r#"{
            "texture_width": 64,
            "texture_height": 64,
            "bones": [
                {"name": "root", "pivot": [0, 0, 0]},
                {"name": "saddle_seat", "parent": "root", "pivot": [0, 48, -12]}
            ],
            "locators": [
                {"name": "passenger", "parent": "saddle_seat", "position": [0, 54, -17]}
            ]
        }"#;
        let compiled = try_compile_astemir(json).expect("compile model with locator");
        let loc = find_part(&compiled.part, "locator:passenger").expect("locator:passenger part");
        assert!(loc.polygons.is_empty());
        // Relative to parent pivot [0, 48, -12]: -(0-0)=0, -(54-48)=-6, (-17 - -12)=-5.
        assert!((loc.pose[0] - 0.0).abs() < 1e-4);
        assert!((loc.pose[1] - (-6.0)).abs() < 1e-4);
        assert!((loc.pose[2] - (-5.0)).abs() < 1e-4);
    }

    #[test]
    fn chorusoatl_hides_saddle_and_snaffle_bones_when_unsaddled() {
        // Matches `ChorusoatlClient.SADDLE_BONES = { "saddle", "bandage_neck", "bandage", "snaffle" }`.
        let compiled = chorusoatl_compiled(false);
        let mut kind = crate::mobs::sensor_scan_tests::kind();
        Arc::make_mut(&mut kind).id = "ec_ad:chorusoatl".to_owned();
        let state = State {
            pos: 0.0,
            speed: 0.0,
            age: 20.0,
            y_rot: 0.0,
            x_rot: 0.0,
            swing: 0.0,
            baby: false,
            partial: 0.0,
        };

        let wild = Mob::new(1, kind.clone(), horizon_core::geometry::Vec3::ZERO, 0.0);
        let mut wild_poses = Poses::new(&compiled.part);
        anim_chorusoatl(&wild, &state, &mut wild_poses);
        for bone in ["saddle", "bandage", "bandage_neck", "snaffle"] {
            assert!(
                wild_poses.is_hidden_named(bone),
                "unsaddled chorusoatl must hide {bone}"
            );
        }

        let mut saddled = Mob::new(2, kind, horizon_core::geometry::Vec3::ZERO, 0.0);
        saddled.extra.set_saddled(true);
        let mut saddled_poses = Poses::new(&compiled.part);
        anim_chorusoatl(&saddled, &state, &mut saddled_poses);
        for bone in ["saddle", "bandage", "bandage_neck", "snaffle"] {
            assert!(
                !saddled_poses.is_hidden_named(bone),
                "saddled chorusoatl must show {bone}"
            );
        }
    }

    #[test]
    fn archies_procedural_sit_and_coralosaur_eyebrow_match_java() {
        let state = State {
            pos: 0.0,
            speed: 0.0,
            age: 20.0,
            y_rot: 0.0,
            x_rot: 0.0,
            swing: 0.0,
            baby: false,
            partial: 0.0,
        };

        // 1. Coralosaur eyebrow visible when unsaddled, hidden when saddled (`!entity.isSaddled()`).
        let coral_c = coralosaur_compiled(false);
        let mut c_kind = crate::mobs::sensor_scan_tests::kind();
        Arc::make_mut(&mut c_kind).id = "ec_ad:coralosaur".to_owned();
        let wild_coral = Mob::new(10, c_kind.clone(), horizon_core::geometry::Vec3::ZERO, 0.0);
        let mut p_wild = Poses::new(&coral_c.part);
        anim_coralosaur(&wild_coral, &state, &mut p_wild);
        assert!(!p_wild.is_hidden_named("eyebrow"));
        let mut sad_coral = Mob::new(11, c_kind, horizon_core::geometry::Vec3::ZERO, 0.0);
        sad_coral.extra.set_saddled(true);
        let mut p_sad = Poses::new(&coral_c.part);
        anim_coralosaur(&sad_coral, &state, &mut p_sad);
        assert!(p_sad.is_hidden_named("eyebrow"));

        // 2. Archie procedural sit lowers root by 0.25 blocks (+4px Y-down) and folds legs.
        let archie_c = archie_compiled();
        let mut a_kind = crate::mobs::sensor_scan_tests::kind();
        Arc::make_mut(&mut a_kind).id = "ec_ad:archie".to_owned();
        let mut archie = Mob::new(12, a_kind, horizon_core::geometry::Vec3::ZERO, 0.0);
        let mut p_stand = Poses::new(&archie_c.part);
        anim_archie(&archie, &state, &mut p_stand);
        archie.extra.sitting = true;
        let mut p_sit = Poses::new(&archie_c.part);
        anim_archie(&archie, &state, &mut p_sit);
        assert!((p_sit.get("root")[1] - p_stand.get("root")[1] - 4.0).abs() < 1e-3);
        assert!((p_sit.get("LeftLeg")[3] - p_stand.get("LeftLeg")[3]).abs() > 1.0);

        // 3. Chorusoatl does not flicker to flight clip purely from `!on_ground`, and lowers body when sitting.
        let ch_c = chorusoatl_compiled(false);
        let mut ch_kind = crate::mobs::sensor_scan_tests::kind();
        Arc::make_mut(&mut ch_kind).id = "ec_ad:chorusoatl".to_owned();
        let mut ch = Mob::new(13, ch_kind, horizon_core::geometry::Vec3::ZERO, 0.0);
        ch.on_ground = true;
        let mut p_ground = Poses::new(&ch_c.part);
        anim_chorusoatl(&ch, &state, &mut p_ground);
        ch.on_ground = false;
        let mut p_hop = Poses::new(&ch_c.part);
        anim_chorusoatl(&ch, &state, &mut p_hop);
        assert!((p_hop.get("wing1")[5] - p_ground.get("wing1")[5]).abs() < 1e-4);
        ch.on_ground = true;
        ch.extra.sitting = true;
        let mut p_ch_sit = Poses::new(&ch_c.part);
        anim_chorusoatl(&ch, &state, &mut p_ch_sit);
        assert!((p_ch_sit.get("body")[1] - p_ground.get("body")[1] - 8.0).abs() < 1e-3);
    }

    #[test]
    fn attachables_first_person_pose_places_all_six_weapons_and_mirrors_left() {
        let bbox_center = |spec: &AttachableSpec, left: bool| -> glam::Vec3 {
            let model = attachable_model(spec).expect("embedded AD attachable");
            let ctx = AttachableCtx {
                item_id: spec.items[0].0,
                left_arm: left,
                first_person: true,
                ..AttachableCtx::default()
            };
            let mut poses = Poses::new(&model);
            pose_attachable_first_person(spec, &ctx, &mut poses);
            let mat = attachable_first_person_pose(spec, left, 0.0, 0.0);
            let mut verts = Vec::new();
            crate::mobs::render::draw(
                &model,
                mat,
                &poses,
                [0.0, 0.0, 1.0, 1.0],
                0xFFFF_FFFF,
                0x00F0,
                0,
                &mut verts,
            );
            assert!(!verts.is_empty(), "{} produced no vertices", spec.id);
            let mut mn = glam::Vec3::splat(f32::INFINITY);
            let mut mx = glam::Vec3::splat(f32::NEG_INFINITY);
            for v in &verts {
                let p = glam::Vec3::from_array(v.pos);
                mn = mn.min(p);
                mx = mx.max(p);
            }
            (mn + mx) * 0.5
        };

        for item in [
            "ec_ad:chorus_scythe",
            "ec_ad:lush_mace",
            "ec_ad:rib_bow",
            "ec_ad:sculk_bow",
            "ec_ad:scorching_horn",
        ] {
            let (spec, _) = lookup_attachable(item).expect(item);
            let right_c = bbox_center(&spec, false);
            let left_c = bbox_center(&spec, true);
            assert!(
                right_c.x > 0.2 && right_c.z < -0.3 && right_c.y > -1.0 && right_c.y < 0.2,
                "{item} right-hand 1P center out of expected camera view: {right_c:?}"
            );
            assert!(
                (left_c.x + right_c.x).abs() < 1e-3
                    && (left_c.y - right_c.y).abs() < 1e-3
                    && (left_c.z - right_c.z).abs() < 1e-3,
                "{item} left-hand 1P mirror mismatch: right={right_c:?} left={left_c:?}"
            );
        }

        let (claws, _) = lookup_attachable("ec_ad:theri_claw_diamond").unwrap();
        let claws_c = bbox_center(&claws, false);
        assert!(
            claws_c.x.abs() < 0.4 && claws_c.z < -0.3,
            "DualHand therimoss_claws must frame both sides in front of camera: {claws_c:?}"
        );

        for kind in [
            AttachableActionKind::Attack,
            AttachableActionKind::Spin,
            AttachableActionKind::Release,
        ] {
            let encoded = encode_attachable_action(kind, 12);
            let (sec, decoded) = decode_attachable_action(encoded, 0.5);
            assert_eq!(decoded, kind);
            assert!((sec - 12.5 / 20.0).abs() < 1e-4);
        }
    }

    #[test]
    fn bedrock_geckolib_rotations_and_mirror_uvs_match_dawnera_convention() {
        let geo = r#"{
            "format_version": "1.12.0",
            "minecraft:geometry": [{
                "description": {"texture_width": 64, "texture_height": 64},
                "bones": [{
                    "name": "jaw",
                    "pivot": [0, 12, -10],
                    "rotation": [-30, 15, 10],
                    "cubes": [{
                        "origin": [-2, 10, -14],
                        "size": [4, 2, 6],
                        "uv": [0, 0],
                        "mirror": true
                    }]
                }]
            }]
        }"#;
        let compiled = try_compile_astemir(geo).expect("Bedrock geo compile");
        let jaw = &compiled.part;
        assert!((jaw.pose[3] - (-30.0_f32).to_radians()).abs() < 1e-5);
        assert!((jaw.pose[4] - 15.0_f32.to_radians()).abs() < 1e-5);
        assert!((jaw.pose[5] - 10.0_f32.to_radians()).abs() < 1e-5);
        // On `mirror: true`, Mojang -X (`east`, face 2) carries the flipped `west` rect [u+d+w+d..u+d+w] = [16..10]/64.
        let east_u0 = jaw.polygons[2].vertices[0][3] * 64.0;
        let east_u1 = jaw.polygons[2].vertices[1][3] * 64.0;
        assert!((east_u0 - 10.0).abs() < 1e-4 && (east_u1 - 16.0).abs() < 1e-4);

        let anim_src = r#"{
            "format_version": "1.8.0",
            "animations": {
                "animation.model.roar": {
                    "animation_length": 1.0,
                    "bones": {
                        "jaw": {"rotation": {"0.0": [72.5, 0, 0]}}
                    }
                }
            }
        }"#;
        let anims = try_compile_player_anims(anim_src).expect("Bedrock anim compile");
        let roar = anims.get("animation.model.roar").unwrap();
        assert!(roar.bedrock_rot);
        let mut poses = Poses::new(jaw);
        let before = poses.get("jaw")[3];
        apply_astemir_anim(roar, 0.0, 1.0, &MolangContext::default(), &mut poses);
        let delta = poses.get("jaw")[3] - before;
        assert!(
            (delta - 72.5_f32.to_radians()).abs() < 1e-4,
            "Bedrock jaw roar +72.5 deg must open jaw DOWN (+72.5 deg in Mojang +Y down), got {delta}"
        );
    }
}
