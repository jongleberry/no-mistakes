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
