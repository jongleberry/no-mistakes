use super::extract_held_client_tests::extract_held_client;

#[test]
fn initialized_closure_reads_do_not_create_exceptional_finalizer_paths() {
    let source = r#"
async function initialized(pool, url1) {
  const c1 = await pool.connect();
  async function finish() {
    try {
      let flag = true;
      if (flag) c1.release(true);
      else c1.release();
    } finally {
      await fetch(url1);
    }
  }
  await finish();
}
async function throwingInitializer(pool, makeFlag, url2) {
  const c2 = await pool.connect();
  async function finish() {
    try {
      let flag = makeFlag();
      if (flag) c2.release(true);
      else c2.release();
    } finally {
      await fetch(url2);
    }
  }
  await finish();
}
async function useBeforeDeclaration(pool, flag, url3) {
  const c3 = await pool.connect();
  async function finish() {
    try {
      const early = flag;
      let flag = true;
      if (flag) c3.release(true);
      else c3.release();
    } finally {
      await fetch(url3);
    }
  }
  await finish();
}
async function classFlag(pool, url5) {
  const c5 = await pool.connect();
  async function finish() {
    try {
      class Flag {}
      if (Flag) c5.release(true);
      else c5.release();
    } finally {
      await fetch(url5);
    }
  }
  await finish();
}
async function switchArms(pool, flag, url4) {
  const c4 = await pool.connect();
  async function finish() {
    try {
      switch (flag) {
        case 1:
          class Mode {}
          let flag = true;
          c4.release();
          break;
        case 2:
          if (flag) c4.release(true);
          else c4.release();
          break;
        default:
          c4.release();
      }
    } finally {
      await fetch(url4);
    }
  }
  await finish();
}
"#;
    let facts = extract_held_client(source);
    let covers = |name, marker| {
        let fetch = source.find(marker).unwrap() as u32;
        facts
            .closure_guards
            .iter()
            .any(|guard| guard.name == name && guard.after_release.contains(&fetch))
    };
    assert!(covers("c1", "fetch(url1)"), "{:?}", facts.closure_guards);
    assert!(!covers("c2", "fetch(url2)"), "{:?}", facts.closure_guards);
    assert!(!covers("c3", "fetch(url3)"), "{:?}", facts.closure_guards);
    assert!(!covers("c4", "fetch(url4)"), "{:?}", facts.closure_guards);
    assert!(covers("c5", "fetch(url5)"), "{:?}", facts.closure_guards);
}

#[test]
fn eager_class_and_catch_destructuring_stay_exceptional() {
    let source = r#"
async function throwingClass(pool, disabled, url6) {
  const c6 = await pool.connect();
  async function finish() {
    try {
      class Mode { static { if (disabled) throw new Error("disabled"); } }
      if (Mode) c6.release(true);
      else c6.release();
    } finally {
      await fetch(url6);
    }
  }
  await finish();
}
async function destructuredCatch(pool, cancelled, url7) {
  const c7 = await pool.connect();
  async function finish() {
    try {
      try {
        if (cancelled) throw null;
        c7.release();
      } catch ({ message }) {
        let flag = true;
        if (flag) c7.release(true);
        else c7.release();
      }
    } finally {
      await fetch(url7);
    }
  }
  await finish();
}
"#;
    let facts = extract_held_client(source);
    let covers = |name, marker| {
        let fetch = source.find(marker).unwrap() as u32;
        facts
            .closure_guards
            .iter()
            .any(|guard| guard.name == name && guard.after_release.contains(&fetch))
    };
    assert!(!covers("c6", "fetch(url6)"), "{:?}", facts.closure_guards);
    assert!(!covers("c7", "fetch(url7)"), "{:?}", facts.closure_guards);
}

#[test]
fn collect_release_names_walks_nested_statement_shapes() {
    use crate::ast::parse;
    use oxc_allocator::Allocator;
    use oxc_span::SourceType;
    use std::path::Path;

    let source = "if (cond) { try { c.release(); } finally { nested.release(); } }";
    let allocator = Allocator::default();
    let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
    let mut names = Vec::new();
    super::extract_held_client_closure_scan::collect_release_names(
        &parsed.program.body,
        &mut names,
    );
    assert_eq!(names, ["c", "nested"]);
}
