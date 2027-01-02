export async function runOnce(fn) {
  await fn();
}

export function returnOnce(fn) {
  return fn();
}

export async function forwardOnce(fn) {
  await runOnce(fn);
}

export function forwardReturn(fn) {
  return forwardOnce(fn);
}

export async function shadowedRun(fn) {
  const invoke = (fn) => fn();
  await fn();
}

export async function storeCallback(fn) {
  const saved = fn;
  await saved();
}

export async function storeOptionCallback(options) {
  const fn = options.fn;
  await fn();
}

export async function loopCallback(fn) {
  for (const item of [1]) await fn();
}

export async function retryCallback(fn) {
  await fn().catch(() => fn());
}

export async function raceCallback(fn) {
  await Promise.race([fn()]);
}

export async function catchCallback(fn) {
  try {
    await fn();
  } catch (error) {}
}

export async function conditionalCallback(fn, flag) {
  if (flag) await fn();
}

export async function twiceCallback(fn) {
  await fn();
  await fn();
}

export function unawaitedCallback(fn) {
  fn();
}

export async function captureThenRun(fn) {
  const saved = () => fn();
  console.log(saved);
  await fn();
}
