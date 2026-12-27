use super::{selection, Access, ArrayExpressionElement, References};

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn array_member(
        &mut self,
        elements: &[ArrayExpressionElement<'ast>],
        path: &[Option<&str>],
        access: Access,
    ) {
        let (key, rest) = selection(path);
        // A named array method does not invoke the stored elements.
        let mut selected = match key {
            None => None,
            Some(name) => {
                let Ok(index) = name.parse::<usize>() else {
                    return;
                };
                Some(index)
            }
        };
        for (index, item) in elements.iter().enumerate() {
            if let ArrayExpressionElement::SpreadElement(spread) = item {
                selected = None;
                self.record_target(&spread.argument);
            } else if selected.is_none_or(|wanted| wanted == index) {
                if let Some(expr) = item.as_expression() {
                    self.descend(expr, rest, access);
                }
            }
        }
    }
}
