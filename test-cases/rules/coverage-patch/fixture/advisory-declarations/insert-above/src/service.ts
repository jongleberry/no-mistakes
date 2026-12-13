export function prelude(): number {
  return 1;
}

export function first(flag: boolean): string | null {
  const helper = [1].map((n) => n + 1);
  if (flag && helper.length > 0) {
    return null;
  }
  return "first";
}

export function second(flag: boolean): string | null {
  if (flag) {
    return null;
  }
  return "second";
}
