use super::extract_held_client_tests::extract_held_client;

#[test]
fn loop_replay_uses_initialized_reads_and_nullish_narrowing() {
    let source = r#"
async function replayInitialized(pool) {
  try {
    let c4;
    for (;;) {
      if (c4) {
        c4.release();
        break;
      }
      c4 = await pool.connect();
    }
  } catch {
    await pool.query("SAFE");
  }
}
async function replayThrowing(pool, more) {
  try {
    let c5;
    for (;;) {
      if (c5 && more()) {
        c5.release();
        break;
      }
      c5 = await pool.connect();
    }
  } catch {
    await pool.query("THROWS");
  }
}
async function explicitNull(pool, stop) {
  let c6;
  for (;;) {
    if (c6 != null) break;
    c6 = await pool.connect();
    if (stop) break;
  }
  c6.release();
  await pool.query("AFTER");
}
async function reversedUndefined(pool, stop) {
  let c7;
  for (;;) {
    if (undefined !== c7) break;
    c7 = await pool.connect();
    if (stop) break;
  }
  c7.release();
  await pool.query("REVERSED");
}
async function unaryGuards(pool) {
  let c9 = await pool.connect();
  if (!c9) c9.release();
  if (-c9) c9.release();
  if (c9 == 1) c9.release();
  c9.release();
  await pool.query("UNARY");
}
"#;
    let facts = extract_held_client(source);
    let covers = |name, marker| {
        let offset = source.find(marker).unwrap() as u32;
        facts.checkouts.iter().any(|checkout| {
            checkout.client_names.iter().any(|held| held == name)
                && checkout.hold_start <= offset
                && checkout.hold_end > offset
        })
    };
    let covers_any = |marker| {
        let offset = source.find(marker).unwrap() as u32;
        facts
            .checkouts
            .iter()
            .any(|checkout| checkout.hold_start <= offset && checkout.hold_end > offset)
    };
    assert!(!covers("c4", "SAFE"), "{:?}", facts.checkouts);
    assert!(covers_any("THROWS"), "{:?}", facts.checkouts);
    assert!(!covers("c6", "AFTER"), "{:?}", facts.checkouts);
    assert!(!covers("c7", "REVERSED"), "{:?}", facts.checkouts);
    assert!(!covers("c9", "UNARY"), "{:?}", facts.checkouts);
}

#[test]
fn switch_case_lexical_shadows_do_not_exempt_outer_checkout_reads() {
    let source = r#"
async function switchShadow(pool, mode) {
  const client = await pool.connect();
  switch (mode) {
    case "setup":
      let client = null;
      break;
    default:
      try {
        if (client) {
        }
      } catch {
        await pool.query("CATCH");
      }
  }
  client.release();
}
"#;
    let facts = extract_held_client(source);
    let offset = source.find("CATCH").unwrap() as u32;
    assert!(
        facts
            .checkouts
            .iter()
            .any(|checkout| checkout.hold_start <= offset && checkout.hold_end > offset),
        "{:?}",
        facts.checkouts
    );
}

#[test]
fn eager_class_and_catch_destructuring_keep_flow_throw_paths() {
    let source = r#"
async function eagerClassFlow(pool, disabled) {
  const client = await pool.connect();
  try {
    class Mode {
      static {
        if (disabled) throw new Error("disabled");
      }
    }
    if (Mode) client.release();
  } finally {
    await pool.query("CLASS");
  }
}
async function destructuredCatchFlow(pool, cancelled) {
  const client = await pool.connect();
  try {
    if (cancelled) throw null;
    client.release();
  } catch ({ message }) {
    client.release();
  } finally {
    await pool.query("CATCH");
  }
}
"#;
    let facts = extract_held_client(source);
    for marker in ["CLASS", "CATCH"] {
        let offset = source.find(marker).unwrap() as u32;
        assert!(
            facts
                .checkouts
                .iter()
                .any(|checkout| checkout.hold_start <= offset && checkout.hold_end > offset),
            "{marker}: {:?}",
            facts.checkouts
        );
    }
}

#[test]
fn extend_moves_every_active_hold_end() {
    let mut active = vec![
        super::extract_held_client_hold::Hold {
            hidden: Vec::new(),
            names: vec!["first".to_owned()],
            conditional: Vec::new(),
            connect_call_start: 1,
            connect_call_end: 2,
            start: 3,
            end: 4,
            factory_end_methods: None,
            scoped_id: None,
        },
        super::extract_held_client_hold::Hold {
            hidden: Vec::new(),
            names: vec!["second".to_owned()],
            conditional: Vec::new(),
            connect_call_start: 5,
            connect_call_end: 6,
            start: 7,
            end: 8,
            factory_end_methods: None,
            scoped_id: None,
        },
    ];
    super::extract_held_client_hold::extend(&mut active, 9);
    assert_eq!(
        active.iter().map(|hold| hold.end).collect::<Vec<_>>(),
        [9, 9]
    );
}
