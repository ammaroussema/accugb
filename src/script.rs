// lua scripting support for tas!
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub enum GuiDraw {
    Text {
        x: f32,
        y: f32,
        text: String,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    },
    Pixel {
        x: f32,
        y: f32,
    },
}

pub enum SaveStateAction {
    Save(usize),
    Load(usize),
}

pub struct ScriptHost<'a> {
    pub frame: u64,
    pub lag_count: u64,
    pub read_byte: &'a dyn Fn(u16) -> u8,
    pub write_byte: &'a mut dyn FnMut(u16, u8),
    pub joypad_in: u8,
    pub joypad_override: Option<u8>,
    pub draws: Vec<GuiDraw>,
    pub logs: Vec<String>,
    pub savestate_actions: Vec<SaveStateAction>,
    pub yielded: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Val {
    Nil,
    Bool(bool),
    Num(i64),
    Str(String),
    Table(HashMap<String, Val>),
}

impl Val {
    fn truthy(&self) -> bool {
        !matches!(self, Val::Nil | Val::Bool(false))
    }

    fn as_num(&self) -> i64 {
        match self {
            Val::Num(n) => *n,
            Val::Bool(b) => *b as i64,
            Val::Str(s) => s.trim().parse::<i64>().unwrap_or(0),
            _ => 0,
        }
    }

    fn display(&self) -> String {
        match self {
            Val::Nil => "nil".to_owned(),
            Val::Bool(b) => b.to_string(),
            Val::Num(n) => n.to_string(),
            Val::Str(s) => s.clone(),
            Val::Table(_) => "<table>".to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Num(i64),
    Str(String),
    Sym(String),
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let bytes = src.as_bytes();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c == '-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == '"' || c == '\'' {
            let q = c;
            i += 1;
            let mut s = String::new();
            while i < bytes.len() && bytes[i] as char != q {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] as char {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        other => s.push(other),
                    }
                } else {
                    s.push(bytes[i] as char);
                }
                i += 1;
            }
            if i >= bytes.len() {
                return Err("Unterminated string".to_owned());
            }
            i += 1;
            out.push(Tok::Str(s));
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            if c == '0' && i + 1 < bytes.len() && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
                i += 2;
                while i < bytes.len() && (bytes[i] as char).is_ascii_hexdigit() {
                    i += 1;
                }
                let n = i64::from_str_radix(&src[start + 2..i], 16)
                    .map_err(|_| "Invalid hex number".to_owned())?;
                out.push(Tok::Num(n));
            } else {
                while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
                    i += 1;
                }
                let n = src[start..i]
                    .parse::<i64>()
                    .map_err(|_| "Invalid number".to_owned())?;
                out.push(Tok::Num(n));
            }
            continue;
        }
        if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(src[start..i].to_owned()));
            continue;
        }
        let two = if i + 1 < bytes.len() {
            Some(&src[i..i + 2])
        } else {
            None
        };
        if let Some(t) = two {
            if matches!(t, "==" | "~=" | "<=" | ">=" | "<<" | ">>" | "..") {
                out.push(Tok::Sym(t.to_owned()));
                i += 2;
                continue;
            }
        }
        out.push(Tok::Sym(c.to_string()));
        i += 1;
    }
    Ok(out)
}

#[derive(Clone, Debug)]
enum Expr {
    Val(Val),
    Var(String),
    TableLit(Vec<(String, Expr)>),
    Call(String, Vec<Expr>),
    Unary(String, Box<Expr>),
    Bin(String, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug)]
enum Stmt {
    Assign(String, Expr),
    Expr(Expr),
    If(Vec<(Expr, Vec<Stmt>)>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    For(String, Expr, Expr, Vec<Stmt>),
    Func(String, Vec<String>, Vec<Stmt>),
    Return(Option<Expr>),
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s == kw)
    }

    fn is_sym(&self, sym: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(s)) if s == sym)
    }

    fn expect_sym(&mut self, sym: &str) -> Result<(), String> {
        if self.is_sym(sym) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("Expected '{sym}'"))
        }
    }

    fn expect_kw(&mut self, kw: &str) -> Result<(), String> {
        if self.is_kw(kw) {
            self.pos += 1;
            Ok(())
        } else {
            Err(format!("Expected '{kw}'"))
        }
    }

    fn parse_block(&mut self, stops: &[&str]) -> Result<Vec<Stmt>, String> {
        let mut stmts = Vec::new();
        while let Some(t) = self.peek() {
            if let Tok::Ident(s) = t {
                if stops.contains(&s.as_str()) {
                    break;
                }
            }
            if self.is_sym(";") {
                self.pos += 1;
                continue;
            }
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        if self.is_kw("local") {
            self.pos += 1;
            if self.is_kw("function") {
                return self.parse_func();
            }
            let Some(Tok::Ident(name)) = self.next() else {
                return Err("Expected variable name".to_owned());
            };
            self.expect_sym("=")?;
            let e = self.parse_expr()?;
            return Ok(Stmt::Assign(name, e));
        }
        if self.is_kw("function") {
            return self.parse_func();
        }
        if self.is_kw("if") {
            self.pos += 1;
            let mut branches = Vec::new();
            let cond = self.parse_expr()?;
            self.expect_kw("then")?;
            let body = self.parse_block(&["elseif", "else", "end"])?;
            branches.push((cond, body));
            while self.is_kw("elseif") {
                self.pos += 1;
                let c = self.parse_expr()?;
                self.expect_kw("then")?;
                let b = self.parse_block(&["elseif", "else", "end"])?;
                branches.push((c, b));
            }
            let else_body = if self.is_kw("else") {
                self.pos += 1;
                self.parse_block(&["end"])?
            } else {
                Vec::new()
            };
            self.expect_kw("end")?;
            return Ok(Stmt::If(branches, else_body));
        }
        if self.is_kw("while") {
            self.pos += 1;
            let cond = self.parse_expr()?;
            self.expect_kw("do")?;
            let body = self.parse_block(&["end"])?;
            self.expect_kw("end")?;
            return Ok(Stmt::While(cond, body));
        }
        if self.is_kw("for") {
            self.pos += 1;
            let Some(Tok::Ident(var)) = self.next() else {
                return Err("Expected loop variable".to_owned());
            };
            self.expect_sym("=")?;
            let start = self.parse_expr()?;
            self.expect_sym(",")?;
            let end = self.parse_expr()?;
            self.expect_kw("do")?;
            let body = self.parse_block(&["end"])?;
            self.expect_kw("end")?;
            return Ok(Stmt::For(var, start, end, body));
        }
        if self.is_kw("return") {
            self.pos += 1;
            if self.is_kw("end") || self.is_kw("else") || self.is_kw("elseif") || self.peek().is_none() {
                return Ok(Stmt::Return(None));
            }
            return Ok(Stmt::Return(Some(self.parse_expr()?)));
        }
        if matches!(self.peek(), Some(Tok::Ident(_)))
            && matches!(self.toks.get(self.pos + 1), Some(Tok::Sym(s)) if s == "=")
        {
            let Some(Tok::Ident(name)) = self.next() else {
                unreachable!();
            };
            self.pos += 1;
            let e = self.parse_expr()?;
            return Ok(Stmt::Assign(name, e));
        }
        Ok(Stmt::Expr(self.parse_expr()?))
    }

    fn parse_func(&mut self) -> Result<Stmt, String> {
        self.pos += 1;
        let Some(Tok::Ident(name)) = self.next() else {
            return Err("Expected function name".to_owned());
        };
        self.expect_sym("(")?;
        let mut params = Vec::new();
        while !self.is_sym(")") {
            let Some(Tok::Ident(p)) = self.next() else {
                return Err("Expected parameter name".to_owned());
            };
            params.push(p);
            if self.is_sym(",") {
                self.pos += 1;
            }
        }
        self.expect_sym(")")?;
        let body = self.parse_block(&["end"])?;
        self.expect_kw("end")?;
        Ok(Stmt::Func(name, params, body))
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_and()?;
        while self.is_kw("or") {
            self.pos += 1;
            let rhs = self.parse_and()?;
            lhs = Expr::Bin("or".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_cmp()?;
        while self.is_kw("and") {
            self.pos += 1;
            let rhs = self.parse_cmp()?;
            lhs = Expr::Bin("and".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_bitor()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Sym(s)) if matches!(s.as_str(), "==" | "~=" | "<" | "<=" | ">" | ">=") => {
                    s.clone()
                }
                _ => break,
            };
            self.pos += 1;
            let rhs = self.parse_bitor()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitor(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_bitxor()?;
        while self.is_sym("|") {
            self.pos += 1;
            let rhs = self.parse_bitxor()?;
            lhs = Expr::Bin("|".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitxor(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_bitand()?;
        while self.is_sym("^") {
            self.pos += 1;
            let rhs = self.parse_bitand()?;
            lhs = Expr::Bin("^".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitand(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_shift()?;
        while self.is_sym("&") {
            self.pos += 1;
            let rhs = self.parse_shift()?;
            lhs = Expr::Bin("&".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_shift(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_concat()?;
        while let Some(Tok::Sym(s)) = self.peek() {
            if s != "<<" && s != ">>" {
                break;
            }
            let op = s.clone();
            self.pos += 1;
            let rhs = self.parse_concat()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_concat(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_add()?;
        while self.is_sym("..") {
            self.pos += 1;
            let rhs = self.parse_add()?;
            lhs = Expr::Bin("..".to_owned(), Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_mul()?;
        while let Some(Tok::Sym(s)) = self.peek() {
            if s != "+" && s != "-" {
                break;
            }
            let op = s.clone();
            self.pos += 1;
            let rhs = self.parse_mul()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        while let Some(Tok::Sym(s)) = self.peek() {
            if s != "*" && s != "/" && s != "%" {
                break;
            }
            let op = s.clone();
            self.pos += 1;
            let rhs = self.parse_unary()?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.is_sym("-") {
            self.pos += 1;
            return Ok(Expr::Unary("-".to_owned(), Box::new(self.parse_unary()?)));
        }
        if self.is_kw("not") {
            self.pos += 1;
            return Ok(Expr::Unary("not".to_owned(), Box::new(self.parse_unary()?)));
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Tok::Num(n)) => Ok(Expr::Val(Val::Num(n))),
            Some(Tok::Str(s)) => Ok(Expr::Val(Val::Str(s))),
            Some(Tok::Sym(s)) if s == "(" => {
                let e = self.parse_expr()?;
                self.expect_sym(")")?;
                Ok(e)
            }
            Some(Tok::Sym(s)) if s == "{" => {
                let mut entries = Vec::new();
                while !self.is_sym("}") {
                    let Some(Tok::Ident(k)) = self.next() else {
                        return Err("Expected table key".to_owned());
                    };
                    self.expect_sym("=")?;
                    let v = self.parse_expr()?;
                    entries.push((k, v));
                    if self.is_sym(",") || self.is_sym(";") {
                        self.pos += 1;
                    }
                }
                self.expect_sym("}")?;
                Ok(Expr::TableLit(entries))
            }
            Some(Tok::Ident(id)) => match id.as_str() {
                "true" => Ok(Expr::Val(Val::Bool(true))),
                "false" => Ok(Expr::Val(Val::Bool(false))),
                "nil" => Ok(Expr::Val(Val::Nil)),
                _ => {
                    let mut full = id;
                    while self.is_sym(".") {
                        self.pos += 1;
                        let Some(Tok::Ident(sub)) = self.next() else {
                            return Err("Expected field name".to_owned());
                        };
                        full.push('.');
                        full.push_str(&sub);
                    }
                    if self.is_sym("(") {
                        self.pos += 1;
                        let mut args = Vec::new();
                        while !self.is_sym(")") {
                            args.push(self.parse_expr()?);
                            if self.is_sym(",") {
                                self.pos += 1;
                            }
                        }
                        self.expect_sym(")")?;
                        Ok(Expr::Call(full, args))
                    } else {
                        Ok(Expr::Var(full))
                    }
                }
            },
            _ => Err("Unexpected token".to_owned()),
        }
    }
}

pub struct TasScriptState {
    pub source: String,
    pub running: bool,
    pub output: Vec<String>,
    pub last_draws: Vec<GuiDraw>,
    initialized: bool,
    vars: HashMap<String, Val>,
    funcs: HashMap<String, (Vec<String>, Vec<Stmt>)>,
    stmts: Vec<Stmt>,
}

impl Default for TasScriptState {
    fn default() -> Self {
        Self {
            source: "gui.text(8, 8, \"F:\" .. emu.framecount())\n".to_owned(),
            running: false,
            output: Vec::new(),
            last_draws: Vec::new(),
            initialized: false,
            vars: HashMap::new(),
            funcs: HashMap::new(),
            stmts: Vec::new(),
        }
    }
}

impl TasScriptState {
    pub fn compile_and_start(&mut self) {
        self.output.clear();
        self.vars.clear();
        self.funcs.clear();
        self.initialized = false;
        match tokenize(&self.source).and_then(|toks| {
            let mut p = Parser { toks, pos: 0 };
            p.parse_block(&[])
        }) {
            Ok(stmts) => {
                self.stmts = stmts;
                self.running = true;
            }
            Err(e) => {
                self.running = false;
                self.output.push(format!("Syntax error: {e}"));
            }
        }
    }

    pub fn stop(&mut self) {
        self.running = false;
        self.initialized = false;
        self.last_draws.clear();
    }

    pub fn run_frame(&mut self, host: &mut ScriptHost<'_>) {
        if !self.running {
            return;
        }
        let has_on_frame = self.initialized && self.funcs.contains_key("on_frame");
        if !self.initialized || !has_on_frame {
            let stmts = self.stmts.clone();
            if let Err(e) = self.exec_block(&stmts, host) {
                self.running = false;
                self.output.push(format!("Runtime error: {e}"));
                return;
            }
            self.initialized = true;
        }
        if let Some((params, body)) = self.funcs.get("on_frame").cloned() {
            if params.is_empty() {
                if let Err(e) = self.exec_block(&body, host) {
                    self.running = false;
                    self.output.push(format!("Runtime error: {e}"));
                }
            }
        }
        if !host.logs.is_empty() {
            self.output.extend(host.logs.drain(..));
            if self.output.len() > 200 {
                let drop_n = self.output.len() - 200;
                self.output.drain(..drop_n);
            }
        }
        self.last_draws = std::mem::take(&mut host.draws);
    }

    fn exec_block(&mut self, stmts: &[Stmt], host: &mut ScriptHost<'_>) -> Result<Option<Val>, String> {
        for s in stmts {
            match s {
                Stmt::Assign(name, expr) => {
                    let v = self.eval(expr, host)?;
                    if host.yielded {
                        return Ok(None);
                    }
                    self.vars.insert(name.clone(), v);
                }
                Stmt::Expr(expr) => {
                    let _ = self.eval(expr, host)?;
                    if host.yielded {
                        return Ok(None);
                    }
                }
                Stmt::If(branches, else_body) => {
                    let mut ran = false;
                    for (cond, body) in branches {
                        if self.eval(cond, host)?.truthy() {
                            if let Some(r) = self.exec_block(body, host)? {
                                return Ok(Some(r));
                            }
                            ran = true;
                            break;
                        }
                    }
                    if !ran {
                        if let Some(r) = self.exec_block(else_body, host)? {
                            return Ok(Some(r));
                        }
                    }
                }
                Stmt::While(cond, body) => {
                    let mut guard = 0usize;
                    while self.eval(cond, host)?.truthy() {
                        guard += 1;
                        if guard > 10_000 {
                            return Err("Loop iteration limit exceeded".to_owned());
                        }
                        if let Some(r) = self.exec_block(body, host)? {
                            return Ok(Some(r));
                        }
                    }
                }
                Stmt::For(var, start, end, body) => {
                    let s = self.eval(start, host)?.as_num();
                    let e = self.eval(end, host)?.as_num();
                    let mut i = s;
                    let mut guard = 0usize;
                    while i <= e {
                        guard += 1;
                        if guard > 10_000 {
                            return Err("Loop iteration limit exceeded".to_owned());
                        }
                        self.vars.insert(var.clone(), Val::Num(i));
                        if let Some(r) = self.exec_block(body, host)? {
                            return Ok(Some(r));
                        }
                        i += 1;
                    }
                }
                Stmt::Func(name, params, body) => {
                    self.funcs
                        .insert(name.clone(), (params.clone(), body.clone()));
                }
                Stmt::Return(expr) => {
                    let v = match expr {
                        Some(e) => self.eval(e, host)?,
                        None => Val::Nil,
                    };
                    return Ok(Some(v));
                }
            }
        }
        Ok(None)
    }

    fn eval(&mut self, expr: &Expr, host: &mut ScriptHost<'_>) -> Result<Val, String> {
        match expr {
            Expr::Val(v) => Ok(v.clone()),
            Expr::Var(name) => Ok(self.vars.get(name).cloned().unwrap_or(Val::Nil)),
            Expr::TableLit(entries) => {
                let mut map = HashMap::new();
                for (k, e) in entries {
                    map.insert(k.clone(), self.eval(e, host)?);
                }
                Ok(Val::Table(map))
            }
            Expr::Unary(op, inner) => {
                let v = self.eval(inner, host)?;
                match op.as_str() {
                    "-" => Ok(Val::Num(-v.as_num())),
                    "not" => Ok(Val::Bool(!v.truthy())),
                    _ => Ok(Val::Nil),
                }
            }
            Expr::Bin(op, l, r) => {
                if op == "and" {
                    let lv = self.eval(l, host)?;
                    return if !lv.truthy() {
                        Ok(lv)
                    } else {
                        self.eval(r, host)
                    };
                }
                if op == "or" {
                    let lv = self.eval(l, host)?;
                    return if lv.truthy() {
                        Ok(lv)
                    } else {
                        self.eval(r, host)
                    };
                }
                let lv = self.eval(l, host)?;
                let rv = self.eval(r, host)?;
                Ok(match op.as_str() {
                    "+" => Val::Num(lv.as_num().wrapping_add(rv.as_num())),
                    "-" => Val::Num(lv.as_num().wrapping_sub(rv.as_num())),
                    "*" => Val::Num(lv.as_num().wrapping_mul(rv.as_num())),
                    "/" => {
                        let d = rv.as_num();
                        Val::Num(if d == 0 { 0 } else { lv.as_num() / d })
                    }
                    "%" => {
                        let d = rv.as_num();
                        Val::Num(if d == 0 { 0 } else { lv.as_num() % d })
                    }
                    "&" => Val::Num(lv.as_num() & rv.as_num()),
                    "|" => Val::Num(lv.as_num() | rv.as_num()),
                    "^" => Val::Num(lv.as_num() ^ rv.as_num()),
                    "<<" => Val::Num(lv.as_num().wrapping_shl(rv.as_num() as u32)),
                    ">>" => Val::Num(lv.as_num().wrapping_shr(rv.as_num() as u32)),
                    ".." => Val::Str(format!("{}{}", lv.display(), rv.display())),
                    "==" => Val::Bool(lv == rv),
                    "~=" => Val::Bool(lv != rv),
                    "<" => Val::Bool(lv.as_num() < rv.as_num()),
                    "<=" => Val::Bool(lv.as_num() <= rv.as_num()),
                    ">" => Val::Bool(lv.as_num() > rv.as_num()),
                    ">=" => Val::Bool(lv.as_num() >= rv.as_num()),
                    _ => Val::Nil,
                })
            }
            Expr::Call(name, args) => {
                let mut evaled = Vec::with_capacity(args.len());
                for a in args {
                    evaled.push(self.eval(a, host)?);
                }
                match name.as_str() {
                    "emu.framecount" => Ok(Val::Num(host.frame as i64)),
                    "emu.lagcount" => Ok(Val::Num(host.lag_count as i64)),
                    "emu.yield" | "emu.frameadvance" => {
                        host.yielded = true;
                        Ok(Val::Nil)
                    }
                    "memory.readbyte" | "memory.read_u8" => {
                        let addr = evaled.first().map_or(0, Val::as_num) as u16;
                        Ok(Val::Num((host.read_byte)(addr) as i64))
                    }
                    "memory.readbyterange" => {
                        let addr = evaled.first().map_or(0, Val::as_num) as u16;
                        let len = evaled.get(1).map_or(0, Val::as_num).clamp(0, 0x10000) as usize;
                        let mut map = HashMap::with_capacity(len);
                        for i in 0..len {
                            let val = (host.read_byte)(addr.wrapping_add(i as u16)) as i64;
                            map.insert((i + 1).to_string(), Val::Num(val));
                        }
                        Ok(Val::Table(map))
                    }
                    "memory.readword" | "memory.read_u16" => {
                        let addr = evaled.first().map_or(0, Val::as_num) as u16;
                        let lo = (host.read_byte)(addr) as i64;
                        let hi = (host.read_byte)(addr.wrapping_add(1)) as i64;
                        Ok(Val::Num(lo | (hi << 8)))
                    }
                    "memory.writebyte" | "memory.write_u8" => {
                        let addr = evaled.first().map_or(0, Val::as_num) as u16;
                        let val = evaled.get(1).map_or(0, Val::as_num) as u8;
                        (host.write_byte)(addr, val);
                        Ok(Val::Nil)
                    }
                    "savestate.save" => {
                        let slot = evaled.first().map_or(0, Val::as_num).clamp(0, 9) as usize;
                        host.savestate_actions.push(SaveStateAction::Save(slot));
                        Ok(Val::Nil)
                    }
                    "savestate.load" => {
                        let slot = evaled.first().map_or(0, Val::as_num).clamp(0, 9) as usize;
                        host.savestate_actions.push(SaveStateAction::Load(slot));
                        Ok(Val::Nil)
                    }
                    "joypad.get" => {
                        let mut map = HashMap::new();
                        let b = host.joypad_in;
                        for (i, k) in [
                            "Right", "Left", "Up", "Down", "A", "B", "Select", "Start",
                        ]
                        .iter()
                        .enumerate()
                        {
                            map.insert((*k).to_owned(), Val::Bool(b & (1 << i) != 0));
                        }
                        Ok(Val::Table(map))
                    }
                    "joypad.set" => {
                        if let Some(Val::Table(map)) = evaled.first() {
                            let mut b = 0u8;
                            let keys = [
                                ("Right", "R", 0u8),
                                ("Left", "L", 1),
                                ("Up", "U", 2),
                                ("Down", "D", 3),
                                ("A", "A", 4),
                                ("B", "B", 5),
                                ("Select", "Sel", 6),
                                ("Start", "Sta", 7),
                            ];
                            for (full, short, bit) in keys {
                                let on = map
                                    .get(full)
                                    .or_else(|| map.get(short))
                                    .map_or(false, Val::truthy);
                                if on {
                                    b |= 1 << bit;
                                }
                            }
                            host.joypad_override = Some(b);
                        }
                        Ok(Val::Nil)
                    }
                    "gui.text" => {
                        let x = evaled.first().map_or(0, Val::as_num) as f32;
                        let y = evaled.get(1).map_or(0, Val::as_num) as f32;
                        let text = evaled.get(2).map_or_else(String::new, Val::display);
                        host.draws.push(GuiDraw::Text { x, y, text });
                        Ok(Val::Nil)
                    }
                    "gui.rect" => {
                        let x = evaled.first().map_or(0, Val::as_num) as f32;
                        let y = evaled.get(1).map_or(0, Val::as_num) as f32;
                        let w = evaled.get(2).map_or(10, Val::as_num) as f32;
                        let h = evaled.get(3).map_or(10, Val::as_num) as f32;
                        host.draws.push(GuiDraw::Rect { x, y, w, h });
                        Ok(Val::Nil)
                    }
                    "gui.line" => {
                        let x1 = evaled.first().map_or(0, Val::as_num) as f32;
                        let y1 = evaled.get(1).map_or(0, Val::as_num) as f32;
                        let x2 = evaled.get(2).map_or(0, Val::as_num) as f32;
                        let y2 = evaled.get(3).map_or(0, Val::as_num) as f32;
                        host.draws.push(GuiDraw::Line { x1, y1, x2, y2 });
                        Ok(Val::Nil)
                    }
                    "gui.pixel" => {
                        let x = evaled.first().map_or(0, Val::as_num) as f32;
                        let y = evaled.get(1).map_or(0, Val::as_num) as f32;
                        host.draws.push(GuiDraw::Pixel { x, y });
                        Ok(Val::Nil)
                    }
                    "print" => {
                        let line: Vec<String> = evaled.iter().map(Val::display).collect();
                        host.logs.push(line.join("\t"));
                        Ok(Val::Nil)
                    }
                    _ => {
                        if let Some((params, body)) = self.funcs.get(name).cloned() {
                            let saved = self.vars.clone();
                            for (p, v) in params.iter().zip(evaled) {
                                self.vars.insert(p.clone(), v);
                            }
                            let res = self.exec_block(&body, host)?;
                            self.vars = saved;
                            Ok(res.unwrap_or(Val::Nil))
                        } else {
                            Err(format!("Unknown function '{name}'"))
                        }
                    }
                }
            }
        }
    }
}
