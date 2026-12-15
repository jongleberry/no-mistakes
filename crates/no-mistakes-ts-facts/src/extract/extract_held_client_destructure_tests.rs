use super::extract_held_client_tests::extract_held_client;

#[test]
fn held_client_literal_destructuring_preserves_only_exact_alias_positions() {
    let source = r#"
async function declared(pool) { const c1 = await pool.connect(); const [a1] = [c1]; a1.release(); }
async function assigned(pool) { const c2 = await pool.connect(); let a2; [a2] = [c2]; a2.release(); }
async function replacement(pool, r) { const c3 = await pool.connect(); const [a3] = [r]; a3.release(); c3.release(); }
async function reordered(pool) { const c4 = await pool.connect(); let a4 = null, copy4; [a4, copy4] = [c4, a4]; copy4.release(); c4.release(); }
async function fallback(pool) { const c5 = await pool.connect(); const [a5 = c5] = [,]; a5.release(); }
async function uncertain(pool, maybe) { const c6 = await pool.connect(); const [a6 = c6] = [maybe]; a6.release(); c6.release(); }
async function nested(pool) { const c7 = await pool.connect(); const [[a7]] = [[c7]]; a7.release(); }
async function nestedReplacement(pool) { const c8 = await pool.connect(); const [[a8]] = [[[c8]]]; a8.release(); c8.release(); }
async function spreadPrefix(pool, others) { const c9 = await pool.connect(); const [a9, ...rest9] = [c9, ...others]; a9.release(); }
async function spreadUnknown(pool, others) { const c10 = await pool.connect(); const [a10] = [...others]; a10.release(); c10.release(); }
async function assignedFallback(pool) { const c11 = await pool.connect(); let a11; [a11 = c11] = []; a11.release(); }
async function destructuredCheckout(pool) { const [c12] = [await pool.connect()]; c12.release(); }
async function defaultAfterWrite(pool) { const c13 = await pool.connect(); let a13 = null, copy13; [a13, copy13 = a13] = [c13,]; copy13.release(); c13.release(); }
async function assignmentShapes(pool, other, obj, items) {
  const c14 = await pool.connect();
  let x, y, z, rest;
  [x] = other;
  [x, y, z] = [...other, x];
  [x, ...rest] = [x];
  ({ x } = obj);
  obj.x = x;
  [x = x] = [x];
  x += 1;
  for (const item of items) {}
  c14.release();
}
async function declarationShapes(pool, other, obj) {
  const c15 = await pool.connect();
  const [d15] = other;
  const [[n15]] = [];
  const { p15 } = obj;
  const [s15, t15] = [...other, c15];
  c15.release();
}
async function replacementWrite(pool, replacement) {
  const c16 = await pool.connect();
  const a16 = c16;
  a16 = replacement;
  a16.release();
  c16.release();
}
"#;

    let facts = extract_held_client(source);
    let has = |names: &[&str]| {
        facts.checkouts.iter().any(|checkout| {
            checkout
                .client_names
                .iter()
                .map(String::as_str)
                .eq(names.iter().copied())
        })
    };
    for (names, expected) in [
        (&["c1", "a1"][..], true),
        (&["c2", "a2"][..], true),
        (&["c3"][..], true),
        (&["c4", "a4"][..], true),
        (&["c5", "a5"][..], true),
        (&["c6"][..], true),
        (&["c7", "a7"][..], true),
        (&["c8"][..], true),
        (&["c9", "a9"][..], true),
        (&["c10"][..], true),
        (&["c11", "a11"][..], true),
        (&["c12"][..], true),
        (&["c13", "a13"][..], true),
        (&["c14"][..], true),
        (&["c15"][..], true),
        (&["c16"][..], true),
        (&["c4", "a4", "copy4"][..], false),
        (&["c13", "a13", "copy13"][..], false),
    ] {
        assert_eq!(has(names), expected, "{names:?} in {:?}", facts.checkouts);
    }
}
