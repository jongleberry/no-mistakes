import { write } from '@data-stores/psql';

export async function alternate(flag: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  if (!flag) return alternate(true);
  return alternate(false);
}

export async function conditional(done: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  return done ? undefined : conditional(true);
}

export async function conjunction(done: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  !done && (await conjunction(true));
}

export async function disjunction(done: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  done || (await disjunction(true));
}

export async function cases(done: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  switch (done) {
    case false:
      return cases(true);
  }
}

export async function mixed(enabled: boolean, retry: boolean): Promise<void> {
  if (enabled && retry) {
    await write('UPDATE flags SET active = true');
    return mixed(true, Math.random() > 0.5);
  }
}

async function invoke(fn: (v: number) => Promise<void>) { await fn(0); }

export async function callback(value: number): Promise<void> {
  await write('UPDATE flags SET active = true');
  if (!value) await invoke((v) => callback(v));
}

export async function template(value: string): Promise<void> {
  await write('UPDATE flags SET active = true');
  if (!value) return template(`${value}`);
}

export async function coerced(value: number | string): Promise<void> {
  await write('UPDATE flags SET active = true');
  if (value == 1) return coerced('1');
}

export async function mutated(opts: { done: boolean }): Promise<void> {
  await write('UPDATE flags SET active = true');
  const next = { done: true };
  next.done = false;
  if (!opts.done) return mutated(next);
}

export async function shared(done: boolean, left: boolean): Promise<void> {
  await write('UPDATE flags SET active = true');
  if (done) return;
  if (left) return shared(true, false);
  return shared(true, true);
}

export async function allKnown(enabled: boolean, retry: boolean): Promise<void> {
  if (enabled && retry) {
    await write('UPDATE flags SET active = true');
    return allKnown(true, true);
  }
}
