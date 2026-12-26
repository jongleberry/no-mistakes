declare function externalHelper(alias: string): string;

export function digestExpr(alias: string): string {
  return `encode(${alias}.body_hash, 'hex')`;
}

export function auditDigestExpr(alias: string, audit: string): string {
  return `${digestExpr(alias)} ||
    CASE WHEN ${audit}.state = 'hold' THEN ':held' ELSE '' END`;
}

export function wrappedAuditDigest(alias: string, audit: string): string {
  return `COALESCE(${auditDigestExpr(alias, audit)}, '')`;
}

// Forward reference, 3-level nesting, reordered/repeated params, and mixed literal arg.
export function outerFilter(first: string, second: string): string {
  return `${middleFilter(second, first)} AND ${first}.active`;
}

export function middleFilter(a: string, b: string): string {
  return `${leafCol(b, `code`)} = ${a}.ref`;
}

export function leafCol(alias: string, col: string): string {
  return `${alias}.${col}`;
}

// Nested call passed as an argument to another template helper.
export function wrapParens(expr: string): string {
  return `(${expr})`;
}

export function nestedArgCall(alias: string): string {
  return `${wrapParens(digestExpr(alias))} IS NOT NULL`;
}

// Unreadable cases: must all return None from template summarization.
export function unknownInner(alias: string): string {
  return `${externalHelper(alias)}`;
}

export function dynamicArg(alias: string): string {
  return `${digestExpr(alias.trim())}`;
}

export function shadowedParam(digestExpr: (a: string) => string): string {
  return `${digestExpr("art")}`;
}

export function wrongArity(alias: string): string {
  return `${(digestExpr as (a: string, b: string) => string)(alias, "extra")}`;
}

export function optionalCall(alias: string): string {
  return `${(digestExpr as ((a: string) => string) | undefined)?.(alias)}`;
}

export function newlineLiteral(alias: string): string {
  return `${leafCol(alias, "a\nb")}`;
}

export function memberCall(alias: string, obj: { f: (a: string) => string }): string {
  return `${obj.f(alias)}`;
}

export function zeroParams(): string {
  return `${digestExpr("art")}`;
}

export function cycleA(alias: string): string {
  return `${cycleB(alias)}`;
}

export function cycleB(alias: string): string {
  return `${cycleA(alias)}`;
}

export function selfCycle(alias: string): string {
  return `${selfCycle(alias)}`;
}

// Slot blowup > MAX_TEMPLATE_SLOTS (64) fails closed.
export function dup2(x: string): string { return `${x} ${x}`; }
export function dup4(x: string): string { return `${dup2(x)} ${dup2(x)}`; }
export function dup8(x: string): string { return `${dup4(x)} ${dup4(x)}`; }
export function dup16(x: string): string { return `${dup8(x)} ${dup8(x)}`; }
export function dup32(x: string): string { return `${dup16(x)} ${dup16(x)}`; }
export function dup64(x: string): string { return `${dup32(x)} ${dup32(x)}`; }
export function dup128(x: string): string { return `${dup64(x)} ${dup64(x)}`; }

// `$` immediately before `${...}` renders as positional digits, not a placeholder.
export function lockClause(mode: string): string {
  return `FOR ${mode}`;
}

export function dollarDirect(a: string, b: string): string {
  return `SELECT $${a} ${b}`;
}

export function dollarInner(alias: string): string {
  return `SELECT $${digestExpr(alias)}`;
}

export function dollarBeforeLock(table: string, n: string, mode: string): string {
  return `SELECT id FROM ${table} WHERE id = $${n} ${lockClause(mode)}`;
}

// Depth chains past MAX_RESOLVE_DEPTH (8) in both declaration orders.
export function leaf0(x: string): string { return `${x}`; }
export function leaf1(x: string): string { return `${leaf0(x)}`; }
export function leaf2(x: string): string { return `${leaf1(x)}`; }
export function leaf3(x: string): string { return `${leaf2(x)}`; }
export function leaf4(x: string): string { return `${leaf3(x)}`; }
export function leaf5(x: string): string { return `${leaf4(x)}`; }
export function leaf6(x: string): string { return `${leaf5(x)}`; }
export function leaf7(x: string): string { return `${leaf6(x)}`; }
export function leaf8(x: string): string { return `${leaf7(x)}`; }
export function leaf9(x: string): string { return `${leaf8(x)}`; }

export function root9(x: string): string { return `${root8(x)}`; }
export function root8(x: string): string { return `${root7(x)}`; }
export function root7(x: string): string { return `${root6(x)}`; }
export function root6(x: string): string { return `${root5(x)}`; }
export function root5(x: string): string { return `${root4(x)}`; }
export function root4(x: string): string { return `${root3(x)}`; }
export function root3(x: string): string { return `${root2(x)}`; }
export function root2(x: string): string { return `${root1(x)}`; }
export function root1(x: string): string { return `${root0(x)}`; }
export function root0(x: string): string { return `${x}`; }
