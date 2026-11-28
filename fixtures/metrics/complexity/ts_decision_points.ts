export function simple(x: number): number {
  return x + 1;
}

export function ifElseChain(x: number): string {
  if (x < 0) {
    return "neg";
  } else if (x === 0) {
    return "zero";
  } else {
    return "pos";
  }
}

export function ternaryAndLogical(a: boolean, b: boolean, c: boolean, d: number | null): number {
  const cond = (a && b) || c;
  return cond ? (d ?? 1) : 0;
}

export function logicalAssign(obj: { a: number; b: number; c: number | null }): number {
  obj.a &&= 1;
  obj.b ||= 2;
  obj.c ??= 3;
  return obj.a + obj.b + obj.c;
}

export function switchCases(x: number): string {
  switch (x) {
    case 1:
      return "one";
    case 2:
      return "two";
    case 3:
      return "three";
    default:
      return "other";
  }
}

export function allLoops(items: number[], obj: Record<string, number>): number {
  let total = 0;
  for (let i = 0; i < items.length; i += 1) {
    total += items[i];
  }
  for (const key in obj) {
    total += obj[key];
  }
  for (const item of items) {
    total += item;
  }
  let n = 3;
  while (n > 0) {
    n -= 1;
  }
  do {
    n += 1;
  } while (n < 2);
  return total + n;
}

export async function tryCatchVsPromiseCatch(p: Promise<number>): Promise<number> {
  try {
    return await p.catch(() => 0);
  } catch {
    return -1;
  }
}

type CondType<T> = T extends string ? () => true : () => false;

export function typeOnlySyntax<T>(x: T, _cb: CondType<T>): T {
  return x;
}
