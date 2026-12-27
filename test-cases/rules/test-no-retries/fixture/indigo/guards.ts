export const echo = <T>(value: T) => value;

export function amend(value: object) {
  return { ...value, retries: 2 };
}

export function choose(value: object) {
  if (enabled()) return value;
  return value;
}

export function alter(value: { retries: number }) {
  value.retries = 2;
  return value;
}

export async function later(value: object) {
  return value;
}

export function fallback(value: object = {}) {
  return value;
}

export function extract({ nested }: { nested: object }) {
  return nested;
}
