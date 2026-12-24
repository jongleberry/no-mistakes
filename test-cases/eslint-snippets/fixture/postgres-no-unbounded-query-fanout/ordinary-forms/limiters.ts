import { inTransaction as inTx, query, withTransaction } from "@example/db";
import { limit, limiter, loadName, queue, retry } from "./limits";

// The limiter decides how many queries run at once.
export const limited = (ids: string[]) =>
  Promise.all(ids.map((id) => limit(() => query("SELECT 1", [id]))));

export const direct = (ids: string[]) => Promise.all(ids.map((id) => query("SELECT 1", [id]))); // report

export const queued = (ids: string[]) =>
  Promise.all(ids.map((id) => queue.add(async () => query("SELECT 1", [id]))));

export const scheduled = (ids: string[]) =>
  Promise.all(ids.map((id) => limiter.schedule({ priority: 1 }, () => query("SELECT 1", [id]))));

export const chained = (ids: string[]) =>
  Promise.all(ids.map((id) => limit(() => query("SELECT 1", [id])).then((rows) => rows.length)));

export const mapsInside = (ids: string[], names: string[]) =>
  Promise.all(ids.map((id) => limit(() => names.map((name) => query("SELECT 1", [id, name])))));

export const named = (ids: string[]) =>
  Promise.all(
    ids.map((id) => {
      const load = () => query("SELECT 1", [id]);
      return limit(load);
    }),
  );

export const namedAndCalled = (ids: string[]) =>
  Promise.all( // report
    ids.map((id) => {
      const load = () => query("SELECT 1", [id]);
      return Promise.race([limit(load), load()]);
    }),
  );

export const kept = (ids: string[]) =>
  Promise.all( // report
    ids.map((id) => {
      const load = () => query("SELECT 1", [id]);
      return { id, load };
    }),
  );

const limitedLoad = (id: string) => limit(() => query("SELECT 1", [id]));
export const byName = (ids: string[]) => Promise.all(ids.map(limitedLoad));

// The argument runs before the limiter does.
export const alreadyStarted = (ids: string[]) =>
  Promise.all(ids.map((id) => limit(query("SELECT 1", [id])))); // report

export const oneOutside = (ids: string[]) =>
  Promise.all( // report
    ids.map(async (id) => {
      await limit(() => query("SELECT 1", [id]));
      await query("SELECT 2", [id]);
    }),
  );

// These calls run the function without a limit.
export const afterLoad = (ids: string[]) =>
  Promise.all(ids.map((id) => loadName(id).then((name) => query("SELECT 1", [name])))); // report

export const afterFailure = (ids: string[]) =>
  Promise.all(ids.map((id) => loadName(id).then(String, () => query("SELECT 1", [id])))); // report

export const nested = (ids: string[], names: string[]) =>
  Promise.all(ids.map((id) => names.map((name) => query("SELECT 1", [id, name])))); // report

export const nestedForwarded = (ids: string[], names: string[]) =>
  Promise.all(ids.map((id) => names.map.call(names, () => query("SELECT 1", [id])))); // report

export const nestedFrom = (ids: string[], names: Set<string>) =>
  Promise.all(ids.map((id) => Array.from(names, (name) => query("SELECT 1", [id, name])))); // report

export const deferred = (ids: string[]) =>
  Promise.all(ids.map((id) => setTimeout(() => query("SELECT 1", [id]), 10))); // report

export const constructed = (ids: string[]) =>
  Promise.all(ids.map((id) => new Promise((done) => query("SELECT 1", [id]).then(done)))); // report

export const tried = (ids: string[]) =>
  Promise.all(ids.map((id) => Promise.try(() => query("SELECT 1", [id])))); // report

export const nextTick = (ids: string[]) =>
  Promise.all(ids.map((id) => process.nextTick(() => query("SELECT 1", [id])))); // report

// Here `limit` receives the function.
export const triedLimited = (ids: string[]) =>
  Promise.all(ids.map((id) => Promise.try(limit, () => query("SELECT 1", [id]))));

export const ownTick = (ids: string[], process: { nextTick: typeof limit }) =>
  Promise.all(ids.map((id) => process.nextTick(() => query("SELECT 1", [id]))));

// A pool method that shares a name with an array method takes the function second.
export const poolMap = (ids: string[], names: string[]) =>
  Promise.all(ids.map((id) => limiter.map(names, (name) => query("SELECT 1", [id, name]))));

export const transactions = (ids: string[]) =>
  Promise.all(ids.map((id) => withTransaction(() => query("SELECT 1", [id])))); // report

export const configuredTransactions = (ids: string[]) =>
  Promise.all(ids.map((id) => inTx(() => query("SELECT 1", [id])))); // report

// Another file decides whether `retry` limits anything.
export const retried = (ids: string[]) =>
  Promise.all(ids.map((id) => retry(() => query("SELECT 1", [id]))));

// Functions of this file that run their parameter at once.
const run = (task: () => Promise<unknown>) => task();
export const forwarded = (ids: string[]) =>
  Promise.all(ids.map((id) => run(() => query("SELECT 1", [id])))); // report

async function timed(this: void, label: string, task: () => Promise<unknown>) {
  const started = Date.now();
  try {
    return await task();
  } finally {
    console.log(label, Date.now() - started);
  }
}
export const measured = (ids: string[]) =>
  Promise.all(ids.map((id) => timed("load", () => query("SELECT 1", [id])))); // report

// A branch or an await after the call cannot hold it back.
declare function writeAudit(rows: unknown): Promise<void>;
declare function isMissing(error: unknown): boolean;

async function logSlow<T>(label: string, task: () => Promise<T>) {
  const start = Date.now();
  const result = await task();
  const ms = Date.now() - start;
  if (ms > 200) console.warn(label, ms);
  return result;
}
export const slowLogged = (ids: string[]) =>
  Promise.all(ids.map((id) => logSlow("load", () => query("SELECT 1", [id])))); // report

async function firstRow(task: () => Promise<unknown[]>) {
  const rows = await task();
  return rows[0] ?? null;
}
export const firstRows = (ids: string[]) =>
  Promise.all(ids.map((id) => firstRow(() => query("SELECT 1", [id])))); // report

async function audited(task: () => Promise<unknown>) {
  const rows = await task();
  await writeAudit(rows);
  return rows;
}
export const auditedRows = (ids: string[]) =>
  Promise.all(ids.map((id) => audited(() => query("SELECT 1", [id])))); // report

async function orMissing(task: () => Promise<unknown>) {
  try {
    return await task();
  } catch (error) {
    if (isMissing(error)) return null;
    throw error;
  }
}
export const missingRows = (ids: string[]) =>
  Promise.all(ids.map((id) => orMissing(() => query("SELECT 1", [id])))); // report

async function orNull(task: () => Promise<unknown>) {
  return await task().catch(() => null);
}
export const nullRows = (ids: string[]) =>
  Promise.all(ids.map((id) => orNull(() => query("SELECT 1", [id])))); // report

async function hasRows(task: () => Promise<unknown[]>) {
  if ((await task()).length > 0) return true;
  return false;
}
export const testedRows = (ids: string[]) =>
  Promise.all(ids.map((id) => hasRows(() => query("SELECT 1", [id])))); // report

// A method counts like a function when nothing outside this file can replace it.
const db = {
  timed: async (task: () => Promise<unknown>) => {
    const rows = await task();
    console.log("done");
    return rows;
  },
  async slotted(task: () => Promise<unknown>) {
    await freeSlot();
    return task();
  },
};
export const objectTimed = (ids: string[]) =>
  Promise.all(ids.map((id) => db.timed(() => query("SELECT 1", [id])))); // report

export const objectSlotted = (ids: string[]) =>
  Promise.all(ids.map((id) => db.slotted(() => query("SELECT 1", [id]))));

export class Users {
  #timed(task: () => Promise<number>): Promise<number>;
  #timed(task: () => Promise<unknown>): Promise<unknown>;
  async #timed(task: () => Promise<unknown>) {
    return await task();
  }

  async #slotted(task: () => Promise<unknown>) {
    await freeSlot();
    return task();
  }

  #replaceable = (task: () => Promise<unknown>) => task();

  timed(task: () => Promise<unknown>) {
    return task();
  }

  privateTimed(ids: string[]) {
    return Promise.all(ids.map((id) => this.#timed(() => query("SELECT 1", [id])))); // report
  }

  privateSlotted(ids: string[]) {
    return Promise.all(ids.map((id) => this.#slotted(() => query("SELECT 1", [id]))));
  }

  privateField(ids: string[]) {
    return Promise.all(ids.map((id) => this.#replaceable(() => query("SELECT 1", [id]))));
  }

  // A subclass can override `timed` with a limiter.
  publicTimed(ids: string[]) {
    return Promise.all(ids.map((id) => this.timed(() => query("SELECT 1", [id]))));
  }

  innerClass(ids: string[]) {
    return class {
      #other = 1;
      load(users: Users) {
        return Promise.all(ids.map((id) => users.#timed(() => query("SELECT 1", [id])))); // report
      }
    };
  }
}

// Another file can replace a method of an exported object.
export const shared = { timed: (task: () => Promise<unknown>) => task() };
export const sharedTimed = (ids: string[]) =>
  Promise.all(ids.map((id) => shared.timed(() => query("SELECT 1", [id]))));

// Functions of this file that can hold their parameter back.
declare function freeSlot(): Promise<void>;
declare const waiting: (() => Promise<unknown>)[];
let active = 0;

async function afterSlot(task: () => Promise<unknown>) {
  await freeSlot();
  return task();
}
export const slotted = (ids: string[]) =>
  Promise.all(ids.map((id) => afterSlot(() => query("SELECT 1", [id]))));

async function afterLoop(task: () => Promise<unknown>) {
  while (active >= 5) await freeSlot();
  return await task();
}
export const looped = (ids: string[]) =>
  Promise.all(ids.map((id) => afterLoop(() => query("SELECT 1", [id]))));

const ifFree = (task: () => Promise<unknown>) => active < 5 && task();
export const skipped = (ids: string[]) =>
  Promise.all(ids.map((id) => ifFree(() => query("SELECT 1", [id]))));

function whenFree(task: () => Promise<unknown>) {
  if (active >= 5) return Promise.reject(new Error("busy"));
  active += 1;
  return task();
}
export const guarded = (ids: string[]) =>
  Promise.all(ids.map((id) => whenFree(() => query("SELECT 1", [id]))));

function enqueue(task: () => Promise<unknown>) {
  waiting.push(task);
}
export const pushed = (ids: string[]) =>
  Promise.all(ids.map((id) => enqueue(() => query("SELECT 1", [id]))));

function later(task: () => Promise<unknown>) {
  return freeSlot().then(() => task());
}
export const delayed = (ids: string[]) =>
  Promise.all(ids.map((id) => later(() => query("SELECT 1", [id]))));

function unpacked({ task }: { task: () => Promise<unknown> }) {
  return task();
}
export const pattern = (ids: string[]) =>
  Promise.all(ids.map((id) => unpacked(() => query("SELECT 1", [id]))));

function* steps(task: () => Promise<unknown>) {
  yield task();
}
export const generated = (ids: string[]) =>
  Promise.all(ids.map((id) => steps(() => query("SELECT 1", [id]))));

declare const settings: [string];
export const unknownPosition = (ids: string[]) =>
  Promise.all(ids.map((id) => timed(...settings, () => query("SELECT 1", [id]))));

// The callback reaches the map through a parameter of a local helper.
async function runBatch(items: string[], update: (id: string) => unknown) {
  await Promise.all(items.map((id) => update(id)));
}
export const helperLimited = (ids: string[]) =>
  runBatch(ids, (id) => limit(() => query("SELECT 1", [id])));

export const helperDirect = (ids: string[]) =>
  runBatch(ids, (id) => loadName(id).then((name) => query("SELECT 1", [name]))); // report
