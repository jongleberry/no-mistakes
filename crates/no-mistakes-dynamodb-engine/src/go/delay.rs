use super::{
    arg, selector,
    syntax::{children, text},
};
use tree_sitter::Node;

struct Delay<'a> {
    source: &'a str,
    time: &'a str,
    rand: Option<&'a str>,
    counter: Option<(&'a str, u32)>,
}

pub(super) fn positive(
    node: Node<'_>,
    source: &str,
    time: &str,
    rand: Option<&str>,
    counter: Option<(&str, u32)>,
) -> bool {
    Delay {
        source,
        time,
        rand,
        counter,
    }
    .bounds(node)
    .is_some_and(|(lo, _)| lo > 0)
}

impl Delay<'_> {
    // Keep both endpoints so overflow cannot turn a proven delay negative.
    fn bounds(&self, node: Node<'_>) -> Option<(i64, i64)> {
        let s = self.source;
        match node.kind() {
            "parenthesized_expression" => self.bounds(children(node).next()?),
            "identifier" => {
                let name = text(node, s);
                if let Some((_, max)) = self.counter.filter(|(id, _)| *id == name) {
                    return Some((0, i64::from(max) - 1));
                }
                let v = i64::from(super::bounds::constant(node, s, name)?);
                Some((v, v))
            }
            "int_literal" => {
                let v = text(node, s).replace('_', "").parse().ok()?;
                Some((v, v))
            }
            "selector_expression" if text(node.child_by_field_name("operand")?, s) == self.time => {
                let unit = match text(node.child_by_field_name("field")?, s) {
                    "Second" => 1_000_000_000,
                    "Millisecond" => 1_000_000,
                    "Microsecond" => 1_000,
                    "Nanosecond" => 1,
                    _ => return None,
                };
                Some((unit, unit))
            }
            "call_expression" if arg(node, 1).is_none() => self.call(node),
            "binary_expression" => self.binary(node),
            _ => None,
        }
    }

    fn binary(&self, node: Node<'_>) -> Option<(i64, i64)> {
        let (left_min, left_max) = self.bounds(node.child_by_field_name("left")?)?;
        let (right_min, right_max) = self.bounds(node.child_by_field_name("right")?)?;
        match text(node.child_by_field_name("operator")?, self.source) {
            "+" => Some((
                left_min.checked_add(right_min)?,
                left_max.checked_add(right_max)?,
            )),
            "*" => Some((
                left_min.checked_mul(right_min)?,
                left_max.checked_mul(right_max)?,
            )),
            "<<" if right_max < 63 => Some((
                left_min.checked_mul(1_i64 << right_min)?,
                left_max.checked_mul(1_i64 << right_max)?,
            )),
            _ => None,
        }
    }
    fn call(&self, node: Node<'_>) -> Option<(i64, i64)> {
        let (pkg, name) = selector(node, self.source)?;
        let (lo, hi) = self.bounds(arg(node, 0)?)?;
        if pkg == self.time && name == "Duration" {
            Some((lo, hi))
        } else if Some(pkg) == self.rand && name == "Intn" && lo > 0 {
            Some((0, hi - 1))
        } else {
            None
        }
    }
}
