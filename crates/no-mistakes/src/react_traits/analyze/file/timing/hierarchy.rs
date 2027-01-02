//! Construction visits every base. Rendering dispatches once, after construction.
use super::{reach::Pending, resolve::Arguments, Timing, When};
use oxc_span::Span;

impl Timing<'_> {
    pub(super) fn expand(
        &self,
        mut class: Span,
        mut args: Arguments,
        when: When,
        render: bool,
        pending: &mut Pending,
    ) {
        if render {
            let mut captured = args.clone();
            if let Some(method) = self.class_member(class, "render", &mut captured, 0) {
                pending.push((method, captured, when));
            }
        }
        let mut seen = crate::fx::fx_set();
        while seen.insert(class) {
            for &entry in self.constructors.get(&class).into_iter().flatten() {
                pending.push((entry, args.clone(), when));
            }
            let Some(base) = self
                .instances
                .classes
                .get(&class)
                .and_then(|c| c.heritage.as_ref())
            else {
                break;
            };
            let Some(parent) = self.base(class, &mut args, 0) else {
                if when != When::Deferred {
                    self.lost(&base.expression, class, &args, pending);
                }
                break;
            };
            class = parent;
        }
    }
}
