import { write } from './db.mjs';

type Callback = (id: string) => Promise<void>;
declare const ROWS: string[];
declare function logCount(count: number): void;

async function noop(_id: string) {}

async function run(cb: Callback) {
  for (const id of ROWS) {
    await cb(id);
  }
}

async function runWithDefault(cb: Callback = write) {
  for (const id of ROWS) {
    await cb(id);
  }
}

async function runAt1(_tag: string, cb: Callback) {
  for (const id of ROWS) {
    await cb(id);
  }
}

async function runFirst(cb: Callback, ..._rest: string[]) {
  for (const id of ROWS) {
    await cb(id);
  }
}

async function forwardViaSpread(cb: Callback) {
  await run(...[cb]);
}

export async function cases(
  unknown: Callback[],
  unknownPair: [string, Callback],
  unknownRest: string[],
  unknownCall: unknown[],
) {
  await run(...[write]);
  await run(...[noop]);

  const args = [write] as const;
  await run(...args);
  const safe = [noop] as const;
  await run(...safe);

  await runWithDefault(...[]);
  const empty = [] as const;
  await runWithDefault(...empty);
  await runWithDefault(...[], noop);
  await runWithDefault(...[undefined]);

  await run(...unknown);
  await runAt1(...unknownPair);

  const mutated: Callback[] = [noop];
  mutated.push(write);
  await run(...mutated);

  await run.call(...(unknownCall as [unknown, Callback]));

  await runFirst(write, ...unknownRest);
  await runFirst(noop, ...unknownRest);

  await forwardViaSpread(write);
  await forwardViaSpread(noop);

  const measured = [write] as const;
  logCount(measured.length);
  logCount(unknown.length);
  await run(...measured);
}

export async function indexedSpread(index: 1) {
  await run(...([write, [noop]] as const)[index]);
  const selected = ([write, [noop]] as const)[index];
  await run(...selected);
}
