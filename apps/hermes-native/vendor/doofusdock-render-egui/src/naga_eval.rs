//! Bounded deterministic CPU evaluator for validated WGSL fragment shaders (P11).
//!
//! Uses `naga::front::wgsl` + `naga::valid::Validator` so theme shaders undergo
//! strict static validation before per-pixel evaluation with step and size bounds.

use egui::Color32;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::{
    BinaryOperator, BuiltIn, Expression, Function, Handle, Literal, MathFunction, Module,
    ScalarKind, ShaderStage, Statement, SwizzleComponent, TypeInner, UnaryOperator, VectorSize,
};
use std::collections::BTreeMap;

pub const MAX_WGSL_SOURCE_BYTES: usize = 64 * 1024;
pub const MAX_SHADER_SURFACE_DIM: u32 = 256;
pub const MAX_STEPS_PER_PIXEL: usize = 4096;
const MAX_LOOP_ITERATIONS: usize = 256;

#[derive(Clone, Debug)]
enum Value {
    Bool(bool),
    I32(i32),
    U32(u32),
    F32(f32),
    Vec2([f32; 2]),
    Vec3([f32; 3]),
    Vec4([f32; 4]),
    IVec2([i32; 2]),
    IVec3([i32; 3]),
    IVec4([i32; 4]),
    UVec2([u32; 2]),
    UVec3([u32; 3]),
    UVec4([u32; 4]),
    Struct(Vec<Value>),
}

impl Value {
    fn as_f32(&self) -> Result<f32, String> {
        match *self {
            Self::F32(v) => Ok(v),
            Self::I32(v) => Ok(v as f32),
            Self::U32(v) => Ok(v as f32),
            Self::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
            _ => Err("Expected scalar f32 value.".into()),
        }
    }

    fn as_i32(&self) -> Result<i32, String> {
        match *self {
            Self::I32(v) => Ok(v),
            Self::U32(v) => Ok(v as i32),
            Self::F32(v) => Ok(v as i32),
            Self::Bool(b) => Ok(i32::from(b)),
            _ => Err("Expected scalar i32 value.".into()),
        }
    }

    fn as_u32(&self) -> Result<u32, String> {
        match *self {
            Self::U32(v) => Ok(v),
            Self::I32(v) => Ok(v as u32),
            Self::F32(v) => Ok(v.max(0.0) as u32),
            Self::Bool(b) => Ok(u32::from(b)),
            _ => Err("Expected scalar u32 value.".into()),
        }
    }

    fn as_bool(&self) -> Result<bool, String> {
        match *self {
            Self::Bool(b) => Ok(b),
            _ => Err("Expected bool value.".into()),
        }
    }

    fn to_f32_lanes(&self) -> Result<Vec<f32>, String> {
        Ok(match *self {
            Self::F32(v) => vec![v],
            Self::I32(v) => vec![v as f32],
            Self::U32(v) => vec![v as f32],
            Self::Vec2(v) => v.to_vec(),
            Self::Vec3(v) => v.to_vec(),
            Self::Vec4(v) => v.to_vec(),
            Self::IVec2(v) => v.into_iter().map(|x| x as f32).collect(),
            Self::IVec3(v) => v.into_iter().map(|x| x as f32).collect(),
            Self::IVec4(v) => v.into_iter().map(|x| x as f32).collect(),
            Self::UVec2(v) => v.into_iter().map(|x| x as f32).collect(),
            Self::UVec3(v) => v.into_iter().map(|x| x as f32).collect(),
            Self::UVec4(v) => v.into_iter().map(|x| x as f32).collect(),
            _ => return Err("Expected numeric vector or scalar.".into()),
        })
    }

    fn from_f32_lanes(lanes: &[f32]) -> Result<Self, String> {
        Ok(match lanes.len() {
            1 => Self::F32(lanes[0]),
            2 => Self::Vec2([lanes[0], lanes[1]]),
            3 => Self::Vec3([lanes[0], lanes[1], lanes[2]]),
            4 => Self::Vec4([lanes[0], lanes[1], lanes[2], lanes[3]]),
            _ => return Err("Invalid f32 vector length.".into()),
        })
    }

    fn get_component(&self, idx: u32) -> Result<Self, String> {
        let i = idx as usize;
        match self {
            Self::Vec2(v) => v.get(i).copied().map(Self::F32),
            Self::Vec3(v) => v.get(i).copied().map(Self::F32),
            Self::Vec4(v) => v.get(i).copied().map(Self::F32),
            Self::IVec2(v) => v.get(i).copied().map(Self::I32),
            Self::IVec3(v) => v.get(i).copied().map(Self::I32),
            Self::IVec4(v) => v.get(i).copied().map(Self::I32),
            Self::UVec2(v) => v.get(i).copied().map(Self::U32),
            Self::UVec3(v) => v.get(i).copied().map(Self::U32),
            Self::UVec4(v) => v.get(i).copied().map(Self::U32),
            Self::Struct(fields) => fields.get(i).cloned(),
            _ => None,
        }
        .ok_or_else(|| format!("Component index {idx} out of bounds."))
    }

    fn as_vec4(&self) -> Result<[f32; 4], String> {
        match *self {
            Self::Vec4(v) => Ok(v),
            _ => Err("Fragment entry point must return vec4<f32>.".into()),
        }
    }
}

/// Pre-parsed and statically validated WGSL fragment module cached across frames.
#[derive(Clone, Debug)]
pub struct CompiledWgslFragment {
    module: Module,
    fragment_ep_idx: usize,
}

impl CompiledWgslFragment {
    /// Parse and validate WGSL source once, locating its `@fragment` entry point.
    pub fn compile(wgsl_source: &str) -> Result<Self, String> {
        if wgsl_source.len() > MAX_WGSL_SOURCE_BYTES {
            return Err(format!(
                "WGSL source exceeds {MAX_WGSL_SOURCE_BYTES} byte limit."
            ));
        }
        let module = naga::front::wgsl::parse_str(wgsl_source)
            .map_err(|e| format!("WGSL parse failed: {}", e.emit_to_string(wgsl_source)))?;
        let _info = Validator::new(ValidationFlags::all(), Capabilities::empty())
            .validate(&module)
            .map_err(|e| format!("WGSL validation failed: {e}"))?;
        let fragment_ep_idx = module
            .entry_points
            .iter()
            .position(|e| e.stage == ShaderStage::Fragment)
            .ok_or_else(|| "WGSL module has no @fragment entry point.".to_owned())?;
        Ok(Self {
            module,
            fragment_ep_idx,
        })
    }

    /// Deterministically evaluate the cached `@fragment` entry point across `width x height`.
    pub fn evaluate(
        &self,
        width: u32,
        height: u32,
        uniforms: &BTreeMap<String, f64>,
    ) -> Result<Vec<Color32>, String> {
        if width == 0
            || height == 0
            || width > MAX_SHADER_SURFACE_DIM
            || height > MAX_SHADER_SURFACE_DIM
        {
            return Err(format!(
                "Shader evaluation dimensions must be 1..={MAX_SHADER_SURFACE_DIM}."
            ));
        }

        let ep = &self.module.entry_points[self.fragment_ep_idx];
        let mut pixels = Vec::with_capacity((width * height) as usize);
        let wf = width as f32;
        let hf = height as f32;

        for y in 0..height {
            let v = (y as f32 + 0.5) / hf;
            for x in 0..width {
                let u = (x as f32 + 0.5) / wf;
                let pos = [x as f32 + 0.5, y as f32 + 0.5, u, v];
                let rgba = eval_fragment_pixel(&self.module, &ep.function, pos, uniforms)?;
                let ch = |c: f32| {
                    let clamped = if c.is_finite() {
                        c.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    (clamped * 255.0).round() as u8
                };
                pixels.push(Color32::from_rgba_unmultiplied(
                    ch(rgba[0]),
                    ch(rgba[1]),
                    ch(rgba[2]),
                    ch(rgba[3]),
                ));
            }
        }

        Ok(pixels)
    }
}

/// Validate and deterministically evaluate a WGSL `@fragment` shader across a
/// `width x height` pixel grid, returning unmultiplied `Color32` pixels row-major.
///
/// The evaluator provides `@builtin(position)` as `vec4<f32>(x + 0.5, y + 0.5, u, v)`
/// where `(u, v)` are normalized `[0..1]` coordinates, and injects any caller-supplied
/// scalar `uniforms` into uniform struct fields (by member name) or matching globals.
pub fn evaluate_wgsl_fragment(
    wgsl_source: &str,
    width: u32,
    height: u32,
    uniforms: &BTreeMap<String, f64>,
) -> Result<Vec<Color32>, String> {
    let compiled = CompiledWgslFragment::compile(wgsl_source)?;
    compiled.evaluate(width, height, uniforms)
}

fn eval_fragment_pixel(
    module: &Module,
    ep_fn: &Function,
    pos: [f32; 4],
    uniforms: &BTreeMap<String, f64>,
) -> Result<[f32; 4], String> {
    let mut args = Vec::with_capacity(ep_fn.arguments.len());
    for arg in &ep_fn.arguments {
        match &arg.binding {
            Some(naga::Binding::BuiltIn(BuiltIn::Position { .. })) => {
                args.push(Value::Vec4(pos));
            }
            _ => match &module.types[arg.ty].inner {
                TypeInner::Struct { members, .. } => {
                    let mut fields = Vec::with_capacity(members.len());
                    for member in members {
                        match &member.binding {
                            Some(naga::Binding::BuiltIn(BuiltIn::Position { .. })) => {
                                fields.push(Value::Vec4(pos));
                            }
                            _ => fields.push(zero_value(module, member.ty)?),
                        }
                    }
                    args.push(Value::Struct(fields));
                }
                _ => args.push(Value::Vec4(pos)),
            },
        }
    }

    let mut steps = 0usize;
    let out = exec_function(module, ep_fn, &args, pos, uniforms, &mut steps)?;
    out.ok_or_else(|| "Fragment shader returned no value.".to_owned())?
        .as_vec4()
}

struct Frame {
    locals: Vec<Value>,
    exprs: BTreeMap<usize, Value>,
}

enum ControlFlow {
    None,
    Break,
    Continue,
    Return(Option<Value>),
}

fn exec_function(
    module: &Module,
    func: &Function,
    args: &[Value],
    pos: [f32; 4],
    uniforms: &BTreeMap<String, f64>,
    steps: &mut usize,
) -> Result<Option<Value>, String> {
    let mut locals = Vec::with_capacity(func.local_variables.len());
    for (_, lv) in func.local_variables.iter() {
        let init = if let Some(init_expr) = lv.init {
            eval_const_expr(module, &module.global_expressions, init_expr)?
        } else {
            zero_value(module, lv.ty)?
        };
        locals.push(init);
    }

    let mut frame = Frame {
        locals,
        exprs: BTreeMap::new(),
    };

    match exec_block(
        module, func, &func.body, args, pos, uniforms, &mut frame, steps,
    )? {
        ControlFlow::Return(val) => Ok(val),
        _ => Ok(None),
    }
}

#[allow(clippy::too_many_arguments)]
fn exec_block(
    module: &Module,
    func: &Function,
    block: &naga::Block,
    args: &[Value],
    pos: [f32; 4],
    uniforms: &BTreeMap<String, f64>,
    frame: &mut Frame,
    steps: &mut usize,
) -> Result<ControlFlow, String> {
    for stmt in block.iter() {
        *steps += 1;
        if *steps > MAX_STEPS_PER_PIXEL {
            return Err("Shader exceeded per-pixel execution step budget.".into());
        }
        match stmt {
            Statement::Emit(range) => {
                for handle in range.clone() {
                    let val = eval_expr(module, func, handle, args, pos, uniforms, frame)?;
                    frame.exprs.insert(handle.index(), val);
                }
            }
            Statement::Block(inner) => {
                let flow = exec_block(module, func, inner, args, pos, uniforms, frame, steps)?;
                if !matches!(flow, ControlFlow::None) {
                    return Ok(flow);
                }
            }
            Statement::Store { pointer, value } => {
                let val = eval_expr(module, func, *value, args, pos, uniforms, frame)?;
                store_pointer(func, *pointer, val, frame)?;
            }
            Statement::If {
                condition,
                accept,
                reject,
            } => {
                let cond =
                    eval_expr(module, func, *condition, args, pos, uniforms, frame)?.as_bool()?;
                let branch = if cond { accept } else { reject };
                let flow = exec_block(module, func, branch, args, pos, uniforms, frame, steps)?;
                if !matches!(flow, ControlFlow::None) {
                    return Ok(flow);
                }
            }
            Statement::Loop {
                body,
                continuing,
                break_if,
            } => {
                for _ in 0..MAX_LOOP_ITERATIONS {
                    let flow = exec_block(module, func, body, args, pos, uniforms, frame, steps)?;
                    match flow {
                        ControlFlow::None | ControlFlow::Continue => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(v) => return Ok(ControlFlow::Return(v)),
                    }
                    let cflow =
                        exec_block(module, func, continuing, args, pos, uniforms, frame, steps)?;
                    match cflow {
                        ControlFlow::None => {}
                        ControlFlow::Break => break,
                        ControlFlow::Return(v) => return Ok(ControlFlow::Return(v)),
                        ControlFlow::Continue => {}
                    }
                    if let Some(cond_expr) = break_if {
                        let b = eval_expr(module, func, *cond_expr, args, pos, uniforms, frame)?
                            .as_bool()?;
                        if b {
                            break;
                        }
                    }
                }
            }
            Statement::Break => return Ok(ControlFlow::Break),
            Statement::Continue => return Ok(ControlFlow::Continue),
            Statement::Return { value } => {
                let ret = match value {
                    Some(expr) => Some(eval_expr(module, func, *expr, args, pos, uniforms, frame)?),
                    None => None,
                };
                return Ok(ControlFlow::Return(ret));
            }
            Statement::Call {
                function,
                arguments,
                result,
            } => {
                let callee = &module.functions[*function];
                let mut call_args = Vec::with_capacity(arguments.len());
                for a in arguments {
                    call_args.push(eval_expr(module, func, *a, args, pos, uniforms, frame)?);
                }
                let ret = exec_function(module, callee, &call_args, pos, uniforms, steps)?;
                if let (Some(res_handle), Some(val)) = (result, ret) {
                    frame.exprs.insert(res_handle.index(), val);
                }
            }
            Statement::Kill => return Err("Shader invoked discard/kill.".into()),
            _ => return Err(format!("Unsupported WGSL statement: {stmt:?}")),
        }
    }
    Ok(ControlFlow::None)
}

fn store_pointer(
    func: &Function,
    pointer: Handle<Expression>,
    val: Value,
    frame: &mut Frame,
) -> Result<(), String> {
    match &func.expressions[pointer] {
        Expression::LocalVariable(lv) => {
            frame.locals[lv.index()] = val;
            Ok(())
        }
        Expression::AccessIndex { base, index } => {
            if let Expression::LocalVariable(lv) = &func.expressions[*base] {
                let target = &mut frame.locals[lv.index()];
                set_component(target, *index, val)
            } else {
                Err("Nested pointer store not supported.".into())
            }
        }
        _ => Err("Unsupported WGSL store pointer target.".into()),
    }
}

fn set_component(target: &mut Value, idx: u32, val: Value) -> Result<(), String> {
    let i = idx as usize;
    match target {
        Value::Vec2(v) => v[i] = val.as_f32()?,
        Value::Vec3(v) => v[i] = val.as_f32()?,
        Value::Vec4(v) => v[i] = val.as_f32()?,
        Value::Struct(fields) => {
            if i >= fields.len() {
                return Err("Struct store field index out of bounds.".into());
            }
            fields[i] = val;
        }
        _ => return Err("Cannot index-store into non-composite local.".into()),
    }
    Ok(())
}

#[allow(clippy::only_used_in_recursion)]
fn eval_expr(
    module: &Module,
    func: &Function,
    handle: Handle<Expression>,
    args: &[Value],
    pos: [f32; 4],
    uniforms: &BTreeMap<String, f64>,
    frame: &Frame,
) -> Result<Value, String> {
    if let Some(cached) = frame.exprs.get(&handle.index()) {
        return Ok(cached.clone());
    }
    match &func.expressions[handle] {
        Expression::Literal(lit) => eval_literal(*lit),
        Expression::Constant(c) => {
            let constant = &module.constants[*c];
            if let Some(name) = &constant.name
                && let Some(&override_val) = uniforms.get(name)
            {
                return Ok(Value::F32(override_val as f32));
            }
            eval_const_expr(module, &module.global_expressions, constant.init)
        }
        Expression::Override(o) => {
            let ov = &module.overrides[*o];
            if let Some(name) = &ov.name
                && let Some(&override_val) = uniforms.get(name)
            {
                return Ok(Value::F32(override_val as f32));
            }
            if let Some(init) = ov.init {
                eval_const_expr(module, &module.global_expressions, init)
            } else {
                zero_value(module, ov.ty)
            }
        }
        Expression::ZeroValue(ty) => zero_value(module, *ty),
        Expression::FunctionArgument(idx) => args
            .get(*idx as usize)
            .cloned()
            .ok_or_else(|| "Function argument index out of range.".to_owned()),
        Expression::Load { pointer } => match &func.expressions[*pointer] {
            Expression::LocalVariable(lv) => frame
                .locals
                .get(lv.index())
                .cloned()
                .ok_or_else(|| "Local variable out of range.".to_owned()),
            Expression::GlobalVariable(gv) => eval_global_variable(module, *gv, uniforms),
            Expression::AccessIndex { base, index } => {
                let base_val = eval_load_pointer(module, func, *base, uniforms, frame)?;
                base_val.get_component(*index)
            }
            other => Err(format!("Unsupported WGSL load pointer: {other:?}")),
        },
        Expression::GlobalVariable(gv) => eval_global_variable(module, *gv, uniforms),
        Expression::AccessIndex { base, index } => {
            if let Expression::GlobalVariable(gv) = &func.expressions[*base] {
                let global = &module.global_variables[*gv];
                if let TypeInner::Struct { members, .. } = &module.types[global.ty].inner
                    && let Some(member) = members.get(*index as usize)
                    && let Some(name) = &member.name
                    && let Some(&v) = uniforms.get(name)
                {
                    return Ok(Value::F32(v as f32));
                }
            }
            let base_val = eval_expr(module, func, *base, args, pos, uniforms, frame)?;
            base_val.get_component(*index)
        }
        Expression::Swizzle {
            size,
            vector,
            pattern,
        } => {
            let base = eval_expr(module, func, *vector, args, pos, uniforms, frame)?;
            let len = match size {
                VectorSize::Bi => 2,
                VectorSize::Tri => 3,
                VectorSize::Quad => 4,
            };
            let lanes = base.to_f32_lanes()?;
            let mut out = Vec::with_capacity(len);
            for comp in pattern.iter().take(len) {
                let idx = match comp {
                    SwizzleComponent::X => 0,
                    SwizzleComponent::Y => 1,
                    SwizzleComponent::Z => 2,
                    SwizzleComponent::W => 3,
                };
                out.push(
                    *lanes
                        .get(idx)
                        .ok_or_else(|| "Swizzle component out of bounds.".to_owned())?,
                );
            }
            Value::from_f32_lanes(&out)
        }
        Expression::Splat { size, value } => {
            let v = eval_expr(module, func, *value, args, pos, uniforms, frame)?;
            let count = match size {
                VectorSize::Bi => 2,
                VectorSize::Tri => 3,
                VectorSize::Quad => 4,
            };
            match v {
                Value::F32(f) => Value::from_f32_lanes(&vec![f; count]),
                Value::I32(i) => Ok(match count {
                    2 => Value::IVec2([i; 2]),
                    3 => Value::IVec3([i; 3]),
                    _ => Value::IVec4([i; 4]),
                }),
                Value::U32(u) => Ok(match count {
                    2 => Value::UVec2([u; 2]),
                    3 => Value::UVec3([u; 3]),
                    _ => Value::UVec4([u; 4]),
                }),
                _ => Err("Unsupported splat operand.".into()),
            }
        }
        Expression::Compose { ty, components } => {
            let mut vals = Vec::with_capacity(components.len());
            for c in components {
                vals.push(eval_expr(module, func, *c, args, pos, uniforms, frame)?);
            }
            compose_type(module, *ty, &vals)
        }
        Expression::Unary { op, expr } => {
            let v = eval_expr(module, func, *expr, args, pos, uniforms, frame)?;
            eval_unary(*op, v)
        }
        Expression::Binary { op, left, right } => {
            let l = eval_expr(module, func, *left, args, pos, uniforms, frame)?;
            let r = eval_expr(module, func, *right, args, pos, uniforms, frame)?;
            eval_binary(*op, l, r)
        }
        Expression::Select {
            condition,
            accept,
            reject,
        } => {
            let cond =
                eval_expr(module, func, *condition, args, pos, uniforms, frame)?.as_bool()?;
            let a = eval_expr(module, func, *accept, args, pos, uniforms, frame)?;
            let b = eval_expr(module, func, *reject, args, pos, uniforms, frame)?;
            Ok(if cond { a } else { b })
        }
        Expression::As {
            expr,
            kind,
            convert: _,
        } => {
            let v = eval_expr(module, func, *expr, args, pos, uniforms, frame)?;
            eval_cast(v, *kind)
        }
        Expression::Math {
            fun,
            arg,
            arg1,
            arg2,
            arg3,
        } => {
            let a = eval_expr(module, func, *arg, args, pos, uniforms, frame)?;
            let b = arg1
                .map(|h| eval_expr(module, func, h, args, pos, uniforms, frame))
                .transpose()?;
            let c = arg2
                .map(|h| eval_expr(module, func, h, args, pos, uniforms, frame))
                .transpose()?;
            let _d = arg3
                .map(|h| eval_expr(module, func, h, args, pos, uniforms, frame))
                .transpose()?;
            eval_math(*fun, a, b, c)
        }
        Expression::LocalVariable(_) => Err("Unexpected bare LocalVariable evaluation.".into()),
        other => Err(format!("Unsupported WGSL expression: {other:?}")),
    }
}

fn eval_load_pointer(
    module: &Module,
    func: &Function,
    pointer: Handle<Expression>,
    uniforms: &BTreeMap<String, f64>,
    frame: &Frame,
) -> Result<Value, String> {
    match &func.expressions[pointer] {
        Expression::LocalVariable(lv) => frame
            .locals
            .get(lv.index())
            .cloned()
            .ok_or_else(|| "Local variable out of range.".to_owned()),
        Expression::GlobalVariable(gv) => eval_global_variable(module, *gv, uniforms),
        _ => Err("Unsupported WGSL load base pointer.".into()),
    }
}

fn eval_global_variable(
    module: &Module,
    gv: Handle<naga::GlobalVariable>,
    uniforms: &BTreeMap<String, f64>,
) -> Result<Value, String> {
    let global = &module.global_variables[gv];
    if let Some(name) = &global.name
        && let Some(&v) = uniforms.get(name)
    {
        return Ok(Value::F32(v as f32));
    }
    if let TypeInner::Struct { members, .. } = &module.types[global.ty].inner {
        let mut fields = Vec::with_capacity(members.len());
        for m in members {
            if let Some(name) = &m.name
                && let Some(&v) = uniforms.get(name)
            {
                fields.push(Value::F32(v as f32));
            } else {
                fields.push(zero_value(module, m.ty)?);
            }
        }
        return Ok(Value::Struct(fields));
    }
    if let Some(init) = global.init {
        eval_const_expr(module, &module.global_expressions, init)
    } else {
        zero_value(module, global.ty)
    }
}

fn eval_literal(lit: Literal) -> Result<Value, String> {
    Ok(match lit {
        Literal::F32(v) => Value::F32(v),
        Literal::F16(v) => Value::F32(f32::from(v)),
        Literal::F64(v) => Value::F32(v as f32),
        Literal::I32(v) => Value::I32(v),
        Literal::U32(v) => Value::U32(v),
        Literal::Bool(v) => Value::Bool(v),
        Literal::AbstractInt(v) => Value::I32(v as i32),
        Literal::AbstractFloat(v) => Value::F32(v as f32),
        Literal::I64(v) => Value::I32(v as i32),
        Literal::U64(v) => Value::U32(v as u32),
    })
}

fn eval_const_expr(
    module: &Module,
    arena: &naga::Arena<Expression>,
    handle: Handle<Expression>,
) -> Result<Value, String> {
    match &arena[handle] {
        Expression::Literal(lit) => eval_literal(*lit),
        Expression::ZeroValue(ty) => zero_value(module, *ty),
        Expression::Compose { ty, components } => {
            let mut vals = Vec::with_capacity(components.len());
            for c in components {
                vals.push(eval_const_expr(module, arena, *c)?);
            }
            compose_type(module, *ty, &vals)
        }
        Expression::Splat { size, value } => {
            let v = eval_const_expr(module, arena, *value)?.as_f32()?;
            let count = match size {
                VectorSize::Bi => 2,
                VectorSize::Tri => 3,
                VectorSize::Quad => 4,
            };
            Value::from_f32_lanes(&vec![v; count])
        }
        other => Err(format!("Unsupported constant WGSL expression: {other:?}")),
    }
}

fn zero_value(module: &Module, ty: Handle<naga::Type>) -> Result<Value, String> {
    Ok(match &module.types[ty].inner {
        TypeInner::Scalar(scalar) => match scalar.kind {
            ScalarKind::Bool => Value::Bool(false),
            ScalarKind::Sint => Value::I32(0),
            ScalarKind::Uint => Value::U32(0),
            ScalarKind::Float => Value::F32(0.0),
            _ => Value::F32(0.0),
        },
        TypeInner::Vector { size, scalar } => {
            let count = match size {
                VectorSize::Bi => 2,
                VectorSize::Tri => 3,
                VectorSize::Quad => 4,
            };
            match scalar.kind {
                ScalarKind::Float => Value::from_f32_lanes(&vec![0.0; count])?,
                ScalarKind::Sint => match count {
                    2 => Value::IVec2([0; 2]),
                    3 => Value::IVec3([0; 3]),
                    _ => Value::IVec4([0; 4]),
                },
                _ => match count {
                    2 => Value::UVec2([0; 2]),
                    3 => Value::UVec3([0; 3]),
                    _ => Value::UVec4([0; 4]),
                },
            }
        }
        TypeInner::Struct { members, .. } => {
            let mut fields = Vec::with_capacity(members.len());
            for m in members {
                fields.push(zero_value(module, m.ty)?);
            }
            Value::Struct(fields)
        }
        _ => Value::F32(0.0),
    })
}

fn compose_type(module: &Module, ty: Handle<naga::Type>, vals: &[Value]) -> Result<Value, String> {
    match &module.types[ty].inner {
        TypeInner::Vector { scalar, .. } => match scalar.kind {
            ScalarKind::Sint => {
                let mut lanes = Vec::new();
                for v in vals {
                    lanes.push(v.as_i32()?);
                }
                Ok(match lanes.len() {
                    2 => Value::IVec2([lanes[0], lanes[1]]),
                    3 => Value::IVec3([lanes[0], lanes[1], lanes[2]]),
                    4 => Value::IVec4([lanes[0], lanes[1], lanes[2], lanes[3]]),
                    _ => return Err("Invalid ivec compose.".into()),
                })
            }
            ScalarKind::Uint => {
                let mut lanes = Vec::new();
                for v in vals {
                    lanes.push(v.as_u32()?);
                }
                Ok(match lanes.len() {
                    2 => Value::UVec2([lanes[0], lanes[1]]),
                    3 => Value::UVec3([lanes[0], lanes[1], lanes[2]]),
                    4 => Value::UVec4([lanes[0], lanes[1], lanes[2], lanes[3]]),
                    _ => return Err("Invalid uvec compose.".into()),
                })
            }
            _ => {
                let mut lanes = Vec::new();
                for v in vals {
                    lanes.extend(v.to_f32_lanes()?);
                }
                Value::from_f32_lanes(&lanes)
            }
        },
        TypeInner::Struct { .. } => Ok(Value::Struct(vals.to_vec())),
        _ => Err("Unsupported WGSL Compose target type.".into()),
    }
}

fn eval_unary(op: UnaryOperator, v: Value) -> Result<Value, String> {
    match op {
        UnaryOperator::Negate => match v {
            Value::I32(x) => Ok(Value::I32(-x)),
            _ => {
                let lanes: Vec<f32> = v.to_f32_lanes()?.into_iter().map(|x| -x).collect();
                Value::from_f32_lanes(&lanes)
            }
        },
        UnaryOperator::LogicalNot => Ok(Value::Bool(!v.as_bool()?)),
        UnaryOperator::BitwiseNot => match v {
            Value::I32(x) => Ok(Value::I32(!x)),
            Value::U32(x) => Ok(Value::U32(!x)),
            _ => Err("Invalid bitwise not operand.".into()),
        },
    }
}

fn eval_binary(op: BinaryOperator, l: Value, r: Value) -> Result<Value, String> {
    match (&l, &r) {
        (Value::Bool(a), Value::Bool(b)) => {
            return match op {
                BinaryOperator::Equal => Ok(Value::Bool(a == b)),
                BinaryOperator::NotEqual => Ok(Value::Bool(a != b)),
                BinaryOperator::LogicalAnd => Ok(Value::Bool(*a && *b)),
                BinaryOperator::LogicalOr => Ok(Value::Bool(*a || *b)),
                _ => Err("Unsupported bool binary op.".into()),
            };
        }
        (Value::U32(a), Value::U32(b)) => {
            return Ok(match op {
                BinaryOperator::Add => Value::U32(a.wrapping_add(*b)),
                BinaryOperator::Subtract => Value::U32(a.wrapping_sub(*b)),
                BinaryOperator::Multiply => Value::U32(a.wrapping_mul(*b)),
                BinaryOperator::Divide => Value::U32(a.checked_div(*b).unwrap_or(0)),
                BinaryOperator::Modulo => Value::U32(a.checked_rem(*b).unwrap_or(0)),
                BinaryOperator::Equal => Value::Bool(a == b),
                BinaryOperator::NotEqual => Value::Bool(a != b),
                BinaryOperator::Less => Value::Bool(a < b),
                BinaryOperator::LessEqual => Value::Bool(a <= b),
                BinaryOperator::Greater => Value::Bool(a > b),
                BinaryOperator::GreaterEqual => Value::Bool(a >= b),
                BinaryOperator::And => Value::U32(a & b),
                BinaryOperator::ExclusiveOr => Value::U32(a ^ b),
                BinaryOperator::InclusiveOr => Value::U32(a | b),
                BinaryOperator::ShiftLeft => Value::U32(a.wrapping_shl(*b)),
                BinaryOperator::ShiftRight => Value::U32(a.wrapping_shr(*b)),
                _ => return Err("Unsupported u32 binary op.".into()),
            });
        }
        (Value::I32(a), Value::I32(b)) => {
            return Ok(match op {
                BinaryOperator::Add => Value::I32(a.wrapping_add(*b)),
                BinaryOperator::Subtract => Value::I32(a.wrapping_sub(*b)),
                BinaryOperator::Multiply => Value::I32(a.wrapping_mul(*b)),
                BinaryOperator::Divide => Value::I32(a.checked_div(*b).unwrap_or(0)),
                BinaryOperator::Modulo => Value::I32(a.checked_rem(*b).unwrap_or(0)),
                BinaryOperator::Equal => Value::Bool(a == b),
                BinaryOperator::NotEqual => Value::Bool(a != b),
                BinaryOperator::Less => Value::Bool(a < b),
                BinaryOperator::LessEqual => Value::Bool(a <= b),
                BinaryOperator::Greater => Value::Bool(a > b),
                BinaryOperator::GreaterEqual => Value::Bool(a >= b),
                BinaryOperator::And => Value::I32(a & b),
                BinaryOperator::ExclusiveOr => Value::I32(a ^ b),
                BinaryOperator::InclusiveOr => Value::I32(a | b),
                _ => return Err("Unsupported i32 binary op.".into()),
            });
        }
        _ => {}
    }

    let ls = l.to_f32_lanes()?;
    let rs = r.to_f32_lanes()?;
    let n = ls.len().max(rs.len());
    let get = |v: &[f32], i: usize| {
        if v.len() == 1 { v[0] } else { v[i] }
    };

    if n == 1 {
        let a = ls[0];
        let b = rs[0];
        match op {
            BinaryOperator::Equal => return Ok(Value::Bool(a == b)),
            BinaryOperator::NotEqual => return Ok(Value::Bool(a != b)),
            BinaryOperator::Less => return Ok(Value::Bool(a < b)),
            BinaryOperator::LessEqual => return Ok(Value::Bool(a <= b)),
            BinaryOperator::Greater => return Ok(Value::Bool(a > b)),
            BinaryOperator::GreaterEqual => return Ok(Value::Bool(a >= b)),
            _ => {}
        }
    }

    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = get(&ls, i);
        let b = get(&rs, i);
        out.push(match op {
            BinaryOperator::Add => a + b,
            BinaryOperator::Subtract => a - b,
            BinaryOperator::Multiply => a * b,
            BinaryOperator::Divide => {
                if b.abs() < 1e-12 {
                    0.0
                } else {
                    a / b
                }
            }
            BinaryOperator::Modulo => {
                if b.abs() < 1e-12 {
                    0.0
                } else {
                    a % b
                }
            }
            _ => return Err(format!("Unsupported float binary op {op:?}.")),
        });
    }
    Value::from_f32_lanes(&out)
}

fn eval_cast(v: Value, kind: ScalarKind) -> Result<Value, String> {
    Ok(match kind {
        ScalarKind::Float => Value::F32(v.as_f32()?),
        ScalarKind::Sint => Value::I32(v.as_i32()?),
        ScalarKind::Uint => Value::U32(v.as_u32()?),
        ScalarKind::Bool => Value::Bool(v.as_f32()? != 0.0),
        _ => return Err("Unsupported WGSL scalar cast.".into()),
    })
}

fn eval_math(
    fun: MathFunction,
    a: Value,
    b: Option<Value>,
    c: Option<Value>,
) -> Result<Value, String> {
    let al = a.to_f32_lanes()?;
    match fun {
        MathFunction::Dot => {
            let bl = b.ok_or("dot missing rhs")?.to_f32_lanes()?;
            let sum = al.iter().zip(bl.iter()).map(|(x, y)| x * y).sum();
            return Ok(Value::F32(sum));
        }
        MathFunction::Length => {
            let sum_sq: f32 = al.iter().map(|x| x * x).sum();
            return Ok(Value::F32(sum_sq.sqrt()));
        }
        MathFunction::Distance => {
            let bl = b.ok_or("distance missing rhs")?.to_f32_lanes()?;
            let sum_sq: f32 = al
                .iter()
                .zip(bl.iter())
                .map(|(x, y)| (x - y) * (x - y))
                .sum();
            return Ok(Value::F32(sum_sq.sqrt()));
        }
        MathFunction::Normalize => {
            let len: f32 = al.iter().map(|x| x * x).sum::<f32>().sqrt();
            let norm: Vec<f32> = if len > 1e-8 {
                al.iter().map(|x| x / len).collect()
            } else {
                vec![0.0; al.len()]
            };
            return Value::from_f32_lanes(&norm);
        }
        _ => {}
    }

    let bl = b.map(|v| v.to_f32_lanes()).transpose()?;
    let cl = c.map(|v| v.to_f32_lanes()).transpose()?;
    let lane = |opt: &Option<Vec<f32>>, i: usize| -> Result<f32, String> {
        let v = opt.as_ref().ok_or("Missing math operand.")?;
        Ok(if v.len() == 1 { v[0] } else { v[i] })
    };

    let mut out = Vec::with_capacity(al.len());
    for (i, &x) in al.iter().enumerate() {
        out.push(match fun {
            MathFunction::Abs => x.abs(),
            MathFunction::Min => x.min(lane(&bl, i)?),
            MathFunction::Max => x.max(lane(&bl, i)?),
            MathFunction::Clamp => x.clamp(lane(&bl, i)?, lane(&cl, i)?),
            MathFunction::Saturate => x.clamp(0.0, 1.0),
            MathFunction::Sin => x.sin(),
            MathFunction::Cos => x.cos(),
            MathFunction::Tan => x.tan(),
            MathFunction::Floor => x.floor(),
            MathFunction::Ceil => x.ceil(),
            MathFunction::Round => x.round(),
            MathFunction::Fract => x.fract(),
            MathFunction::Sqrt => x.max(0.0).sqrt(),
            MathFunction::Pow => x.powf(lane(&bl, i)?),
            MathFunction::Exp => x.exp(),
            MathFunction::Log => x.max(1e-8).ln(),
            MathFunction::Sign => {
                if x > 0.0 {
                    1.0
                } else if x < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
            MathFunction::Mix => {
                let y = lane(&bl, i)?;
                let t = lane(&cl, i)?;
                x + (y - x) * t
            }
            MathFunction::Step => {
                let val = lane(&bl, i)?;
                if val < x { 0.0 } else { 1.0 }
            }
            MathFunction::SmoothStep => {
                let e1 = lane(&bl, i)?;
                let val = lane(&cl, i)?;
                let denom = e1 - x;
                let t = if denom.abs() < 1e-8 {
                    0.0
                } else {
                    ((val - x) / denom).clamp(0.0, 1.0)
                };
                t * t * (3.0 - 2.0 * t)
            }
            other => return Err(format!("Unsupported WGSL math function: {other:?}")),
        });
    }
    Value::from_f32_lanes(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_anisotropic_brushed_copper_wgsl_shader() {
        let wgsl = r#"
@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let u = pos.z;
    let v = pos.w;
    let diag = clamp(u * 0.5 + v * 0.5, 0.0, 1.0);
    let grain = 0.06 * sin(pos.x * 1.4 + pos.y * 0.35) + 0.04 * cos(pos.y * 2.1);
    let sheen = exp(-pow((diag - 0.32) * 3.2, 2.0)) * 0.16;
    let r = clamp(0.76 + sheen + grain, 0.0, 1.0);
    let g = clamp(0.51 + sheen * 0.8 + grain * 0.7, 0.0, 1.0);
    let b = clamp(0.32 + sheen * 0.6 + grain * 0.5, 0.0, 1.0);
    return vec4<f32>(r, g, b, 1.0);
}
"#;
        let pixels = evaluate_wgsl_fragment(wgsl, 48, 32, &BTreeMap::new()).unwrap();
        assert_eq!(pixels.len(), 48 * 32);
        // Must have spatial variation (not flat fallback) and warm copper dominance (r > g > b).
        let unique: std::collections::BTreeSet<[u8; 4]> =
            pixels.iter().map(|c| c.to_array()).collect();
        assert!(unique.len() > 20, "copper shader must vary spatially");
        let center = pixels[16 * 48 + 24];
        assert!(center.r() > center.g() && center.g() > center.b());
    }

    #[test]
    fn evaluates_scanline_and_rejects_invalid_wgsl() {
        let scan_wgsl = r#"
@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let odd = (u32(pos.y) & 1u) == 1u;
    let lum = select(0.9, 0.3, odd);
    return vec4<f32>(0.1 * lum, 0.85 * lum, 0.82 * lum, 1.0);
}
"#;
        let pixels = evaluate_wgsl_fragment(scan_wgsl, 16, 8, &BTreeMap::new()).unwrap();
        assert_ne!(pixels[0], pixels[16]);
        assert!(pixels[0].g() > pixels[16].g());

        assert!(evaluate_wgsl_fragment("not valid wgsl @@@", 8, 8, &BTreeMap::new()).is_err());
    }
}
