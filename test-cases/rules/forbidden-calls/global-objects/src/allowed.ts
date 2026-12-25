type Clock = { setTimeout(run: () => void, ms: number): void };

export function schedule(window: Clock, clock: Clock) {
  window.setTimeout(() => {}, 1);
  clock.setTimeout(() => {}, 1);
}

export function local(clock: Clock) {
  const globalThis = clock;
  globalThis.setTimeout(() => {}, 1);
}

export function other() {
  window.clearTimeout(1);
  globalThis.queueMicrotask(() => {});
}
