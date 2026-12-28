type Bindings = BTreeMap<String, String>;

impl<'a> Reads<'_, 'a> {
    fn exception_paths(&mut self, body: &'a [Stmt]) -> Bindings {
        self.protected.push(self.imports.clone());
        self.visit_body(body);
        self.protected.pop().expect("protected body")
    }

    fn statements(&mut self, body: &'a [Stmt]) {
        for (index, stmt) in body.iter().enumerate() {
            self.visit_stmt(stmt);
            // A later expression can raise before the arm exits or overwrites
            // a binding. Save each prefix, including those inside nested arms.
            let mut frames = std::mem::take(&mut self.protected);
            for bindings in &mut frames {
                self.join_exit(bindings);
            }
            self.protected = frames;
            if super::names::terminates(stmt) {
                self.scan_tail(&body[index + 1..]);
                break;
            }
        }
    }

    fn finalize(&mut self, body: &'a [Stmt], mut pending: Bindings, jumps: LoopExits) {
        self.join_exit(&mut pending);
        let resumes = !body.iter().any(super::names::terminates);
        if self.exceptional {
            // Bound nested cleanup walks. The combined input includes all
            // jumps, so each surviving destination keeps every possible URL.
            self.imports = pending;
            self.visit_body(body);
            if resumes {
                if jumps.breaks.is_some() {
                    self.record_jump(true);
                }
                if jumps.normal.is_some() {
                    self.record_jump(false);
                }
            }
            return;
        }

        // Return and unhandled exceptions run cleanup but cannot fall
        // through. A loop jump resumes with cleanup's output unless cleanup
        // itself transfers control. Such transfers are recorded by visit_body.
        let normal = self.imports.clone();
        let deferred = self.deferred.len();
        self.exceptional = true;
        if pending != normal {
            self.imports = pending;
            self.visit_body(body);
        }
        for (input, breaking) in [(jumps.breaks, true), (jumps.normal, false)] {
            if let Some(bindings) = input {
                self.imports = bindings;
                self.visit_body(body);
                if resumes {
                    self.record_jump(breaking);
                }
            }
        }
        self.exceptional = false;
        self.deferred.truncate(deferred);
        self.imports = normal;
        self.visit_body(body);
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
