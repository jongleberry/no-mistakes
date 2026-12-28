// A handler or suppressing context manager sees exceptions. A finally
// block also runs on return, break and continue, before the next statement
// in the enclosing body can observe the ordinary branch join.
struct Protected {
    cleanup: bool,
    bindings: BTreeMap<String, String>,
}

impl<'a> Reads<'_, 'a> {
    fn protect(&mut self, cleanup: bool) {
        self.protected.push(Protected {
            cleanup,
            bindings: self.imports.clone(),
        });
    }

    fn finish_protection(&mut self) -> BTreeMap<String, String> {
        self.protected.pop().expect("protected body").bindings
    }

    fn exception_paths(&mut self, body: &'a [Stmt]) -> BTreeMap<String, String> {
        self.protect(false);
        self.statements(body, true);
        self.finish_protection()
    }

    fn record_prefix(&mut self) {
        let mut frame = self.protected.pop().expect("protected body");
        self.join_exit(&mut frame.bindings);
        self.protected.push(frame);
    }

    fn statements(&mut self, body: &'a [Stmt], prefixes: bool) {
        for (index, stmt) in body.iter().enumerate() {
            self.visit_stmt(stmt);
            if super::names::terminates(stmt) {
                // Compound statements have already recorded their individual exits.
                if matches!(
                    stmt,
                    Stmt::Raise(_) | Stmt::Return(_) | Stmt::Break(_) | Stmt::Continue(_)
                ) {
                    let mut frames = std::mem::take(&mut self.protected);
                    for frame in &mut frames {
                        if frame.cleanup || stmt.is_raise_stmt() {
                            self.join_exit(&mut frame.bindings);
                        }
                    }
                    self.protected = frames;
                }
                self.scan_tail(&body[index + 1..]);
                break;
            }
            if prefixes {
                self.record_prefix();
            }
        }
    }

    // Keep syntactic request and file-read edges even in disabled code.
    // Its assignments and control transfers cannot affect reachable paths.
    fn scan_tail(&mut self, tail: &'a [Stmt]) {
        if tail.is_empty() {
            return;
        }
        let imports = self.imports.clone();
        let loops = std::mem::take(&mut self.loops);
        let protected = std::mem::take(&mut self.protected);
        for stmt in tail {
            self.visit_stmt(stmt);
        }
        self.protected = protected;
        self.loops = loops;
        self.imports = imports;
    }
}

impl LoopExits {
    // A break or continue can skip a write, or be the only arm writing
    // the name. Even a nonempty loop has an input on the untouched path.
    fn restore_unchanged(&self, bindings: &mut BTreeMap<String, String>) {
        for (key, original) in &self.entry {
            if let Some(value) = bindings.get_mut(key).filter(|v| *v == "<loop value>") {
                value.clone_from(original);
            }
        }
    }
}
