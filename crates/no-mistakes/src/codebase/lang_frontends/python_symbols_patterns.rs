impl Reader<'_> {
    fn bind_pattern(&mut self, pattern: &ruff_python_ast::Pattern, offset: u32) {
        use ruff_python_ast::{MappingPatternItem, Pattern};
        match pattern {
            Pattern::MatchAs(as_) => {
                if let Some(pattern) = &as_.pattern {
                    self.bind_pattern(pattern, offset);
                }
                if let Some(name) = &as_.name {
                    self.bind(name.as_str(), None, offset);
                }
            }
            Pattern::MatchStar(star) => {
                if let Some(name) = &star.name {
                    self.bind(name.as_str(), None, offset);
                }
            }
            Pattern::MatchSequence(sequence) => {
                for pattern in &sequence.patterns {
                    self.bind_pattern(pattern, offset);
                }
            }
            Pattern::MatchMapping(mapping) => {
                for item in &mapping.items {
                    match item {
                        MappingPatternItem::KeyPatternPair { pattern, .. } => {
                            self.bind_pattern(pattern, offset);
                        }
                        MappingPatternItem::Rest(name) => {
                            self.bind(name.as_str(), None, offset);
                        }
                    }
                }
            }
            Pattern::MatchClass(class) => {
                for item in &class.arguments.items {
                    self.bind_pattern(item.pattern(), offset);
                }
            }
            Pattern::MatchOr(or) => {
                for pattern in &or.patterns {
                    self.bind_pattern(pattern, offset);
                }
            }
            Pattern::MatchValue(_) | Pattern::MatchSingleton(_) => {}
        }
    }
}
