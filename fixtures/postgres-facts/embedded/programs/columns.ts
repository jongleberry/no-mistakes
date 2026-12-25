const NAMES = ["id", "label"] as const;
const PASSED = ["id", "label"] as const;
const CALLED = ["id", "label"] as const;
const SLICED = ["id", "label"] as const;
const QUALIFIED = true;

export function aliased(alias: string) {
  return NAMES.map((name) => `${alias}.${name}`).join(", ");
}

export function optionalAlias(alias?: string) {
  const prefix = alias ? `${alias}.` : "";
  return NAMES.map((name) => `${prefix}${name}`).join(", ");
}

function joinColumns(names: readonly string[], alias: string) {
  return names.map((name) => `${alias}.${name}`).join(", ");
}

export function nested(alias: string) {
  return joinColumns(PASSED, alias);
}

export function branches(alias: string) {
  if (alias === "w") {
    const text = NAMES.join(", ");
    return text;
  }
  return alias ? NAMES.join(" || ") : "id";
}

export function callbackForms(alias: string, wide: boolean) {
  return NAMES.map((name) => (!wide && name !== "id" ? `${alias}.${name}` : name || "x")).join(", ");
}

export function constantTest(alias: string) {
  return NAMES.map((name) => (name !== "id" && QUALIFIED ? `${alias}.${name}` : name)).join(", ");
}

export function ordinary(parts: string[]) {
  return parts.join(" ");
}

export function callsOrdinary(parts: string[]) {
  ordinary(parts);
  return "SELECT 1";
}

export function twoParameters(alias: string) {
  return NAMES.map((name, index) => `${alias}.${name}${index}`).join(", ");
}

export function destructured(alias: string) {
  return [[alias]].map(([name]) => `${name}`).join(", ");
}

export function called(alias: string) {
  return CALLED.map((name) => ordinary([alias, name])).join(", ");
}

export function multiline(alias: string) {
  return [alias, "a\nb"].join(", ");
}

export function chained(alias: string) {
  return SLICED.slice(1).map((name) => `${alias}.${name}`).join(", ");
}
