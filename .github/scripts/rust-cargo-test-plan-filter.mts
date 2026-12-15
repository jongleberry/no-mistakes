const VALID_TARGET = /^[A-Za-z0-9_-]+$/;
const sanitizeLine = (text) =>
  String(text ?? "")
    .replace(/[\r\n]+/g, " ")
    .trim();
const failClosed = (reason) => ({
  active: false,
  libFilter: "",
  integrationFilter: "",
  fallbackReason: sanitizeLine(reason),
});

function parseTargetClause(target) {
  const args = Array.isArray(target?.runner_args) ? target.runner_args : null;
  if (!args) return { kind: "unknown" };
  let expr = null;
  const eIdx = args.indexOf("-E");
  if (eIdx !== -1) {
    if (typeof args[eIdx + 1] !== "string" || !args[eIdx + 1]) return { kind: "unknown" };
    expr = args[eIdx + 1];
  }
  if (args.includes("--lib")) return { kind: "lib", expr };
  for (const [flag, prefix] of [
    ["--test", "no-mistakes::"],
    ["--bin", "no-mistakes::bin/"],
  ]) {
    const idx = args.indexOf(flag);
    if (idx === -1) continue;
    const name = args[idx + 1];
    if (typeof name !== "string" || !VALID_TARGET.test(name)) return { kind: "unknown" };
    const bin = `binary_id(=${prefix}${name})`;
    return { kind: "integration", clause: expr ? `(${bin} & (${expr}))` : bin };
  }
  return { kind: "unknown" };
}

function composeFilter(full, clauses, isLib, maxFilterLength) {
  if (full) return { filter: "", reason: `${isLib ? "lib" : "integration"}-unresolved` };
  if (clauses.length === 0) return { filter: "!package(=no-mistakes)", reason: "" };
  const body = isLib
    ? `(binary_id(=no-mistakes) & (${clauses.length === 1 ? clauses[0] : clauses.map((e) => `(${e})`).join(" | ")}))`
    : clauses.join(" | ");
  const candidate = `!package(=no-mistakes) | ${body}`;
  if (candidate.length > maxFilterLength) {
    return { filter: "", reason: `${isLib ? "lib" : "integration"}-filter-too-long` };
  }
  return { filter: candidate, reason: "" };
}

function buildCargoFilterPlan(plan, { maxFilterLength = 4000 } = {}) {
  if (!plan || typeof plan !== "object") return failClosed("invalid-plan");
  if (plan.fallback_triggered === true)
    return failClosed(plan.fallback_reason || "fallback-triggered");
  if (Array.isArray(plan.unaccounted_changed_files) && plan.unaccounted_changed_files.length > 0) {
    return failClosed("unaccounted-rust-inputs");
  }
  let libFull = false;
  let integrationFull = false;
  for (const warning of Array.isArray(plan.warnings) ? plan.warnings : []) {
    if (warning?.type !== "cargo-target-unresolved") continue;
    const file = typeof warning.file === "string" ? warning.file : "";
    if (!file.startsWith("crates/no-mistakes/")) continue;
    if (file.startsWith("crates/no-mistakes/tests/")) integrationFull = true;
    else if (file.startsWith("crates/no-mistakes/src/main")) libFull = integrationFull = true;
    else libFull = true;
  }
  const libExprs = new Set();
  const integrationClauses = new Set();
  for (const target of Array.isArray(plan.execution_targets) ? plan.execution_targets : []) {
    if (target?.runner !== "cargo" || target?.project !== "no-mistakes") continue;
    // Integration tests can run the CLI via CARGO_BIN_EXE without importing
    // its Rust modules. A binary hit cannot bound those subprocess consumers.
    if (Array.isArray(target.runner_args) && target.runner_args.includes("--bin")) {
      integrationFull = true;
      continue;
    }
    const parsed = parseTargetClause(target);
    if (parsed.kind === "lib") {
      if (parsed.expr) libExprs.add(parsed.expr);
      else libFull = true;
    } else if (parsed.kind === "integration") integrationClauses.add(parsed.clause);
    else libFull = integrationFull = true;
  }
  const lib = composeFilter(libFull, [...libExprs], true, maxFilterLength);
  const integration = composeFilter(
    integrationFull,
    [...integrationClauses],
    false,
    maxFilterLength,
  );
  return {
    active: Boolean(lib.filter || integration.filter),
    libFilter: lib.filter,
    integrationFilter: integration.filter,
    fallbackReason: [lib.reason, integration.reason].filter(Boolean).join(","),
  };
}

export { buildCargoFilterPlan, failClosed, parseTargetClause, sanitizeLine };
