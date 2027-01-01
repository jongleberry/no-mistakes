export function pureCountdown(n: number): number {
  if (n <= 0) return 0;
  return pureCountdown(n - 1);
}

export function ping(n: number): number {
  if (n <= 0) return 0;
  return pong(n - 1);
}

export function pong(n: number): number {
  if (n <= 0) return 0;
  return ping(n - 1);
}
