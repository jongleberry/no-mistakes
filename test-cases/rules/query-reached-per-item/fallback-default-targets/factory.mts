async function noop() {}

export function makeCallback(flag: boolean): (() => Promise<void>) | undefined {
  if (flag) return noop;
  return undefined;
}

export function makeAlwaysCallback(): () => Promise<void> {
  return noop;
}
