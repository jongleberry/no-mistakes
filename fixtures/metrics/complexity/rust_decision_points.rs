pub fn simple(x: i32) -> i32 {
    x + 1
}

pub fn if_else_chain(x: i32) -> &'static str {
    if x < 0 {
        "neg"
    } else if x == 0 {
        "zero"
    } else {
        "pos"
    }
}

pub fn logical_ops(a: bool, b: bool, c: bool) -> bool {
    (a && b) || c
}

pub fn loops(items: &[i32]) -> i32 {
    let mut sum = 0;
    for item in items {
        sum += *item;
    }
    let mut n = 3;
    while n > 0 {
        n -= 1;
    }
    loop {
        if sum >= 0 {
            break;
        }
        sum += 1;
    }
    sum
}

pub fn match_arms_and_guards(x: Option<i32>) -> i32 {
    match x {
        Some(v) if v > 0 => v,
        Some(v) => -v,
        None => 0,
    }
}

pub fn match_wildcard(x: i32) -> i32 {
    match x {
        1 => 10,
        2 => 20,
        _ => 0,
    }
}

pub fn try_operator(input: Result<Option<i32>, ()>) -> Result<i32, ()> {
    let opt = input?;
    let val = opt.ok_or(())?;
    Ok(val)
}

pub fn outer_with_nested_and_closure(items: &[i32]) -> usize {
    fn inner_helper(v: i32) -> i32 {
        if v > 0 {
            v
        } else {
            0
        }
    }
    if items.is_empty() {
        return 0;
    }
    items
        .iter()
        .filter(|x| **x > 1 && **x < 10)
        .map(|x| inner_helper(*x))
        .count()
}

pub struct Engine;

impl Engine {
    pub fn run(&self, ok: bool) -> i32 {
        if ok { 1 } else { 0 }
    }
}

pub trait Runner {
    fn decl(&self);
    fn default_run(&self, ok: bool) -> i32 {
        if ok { 1 } else { 0 }
    }
}

pub fn let_else_branch(x: Option<i32>) -> i32 {
    let base = 1;
    let Some(v) = x else {
        return 0;
    };
    base + v
}
