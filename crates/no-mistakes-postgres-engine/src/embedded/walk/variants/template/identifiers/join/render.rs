use super::plain_value;
use super::{Paster, Recovered};
use crate::embedded::source_positions::pin_unmapped;
impl Paster {
    pub(in super::super) fn join(
        &self,
        values: &[String],
        separator: &str,
        start: u32,
        line: u32,
    ) -> Option<Recovered> {
        if !values.iter().all(|value| plain_value(value)) {
            return None;
        }
        let fixed = |value: &str| {
            let mut fragment = self.pieces[0].clone();
            fragment.line = line;
            fragment.sql = value.to_owned();
            fragment.origins = vec![start; value.len()];
            fragment.positions = Vec::new();
            pin_unmapped(&mut fragment.positions, value, line);
            fragment
        };
        let mut text = if values.is_empty() {
            fixed("")
        } else {
            self.pieces[0].clone()
        };
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                text.append_sql(&fixed(separator));
                text.append_sql(&self.pieces[0]);
            }
            for (hole, piece) in self.holes.iter().zip(&self.pieces[1..]) {
                match hole {
                    Some((first, later)) => text.append_sql(if index == 0 { first } else { later }),
                    None => text.append_sql(&fixed(value)),
                }
                text.append_sql(piece);
            }
        }
        Some(text)
    }
}
