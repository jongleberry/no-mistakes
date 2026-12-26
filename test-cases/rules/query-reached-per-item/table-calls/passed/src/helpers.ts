import { load, trim } from "./load";

type Run = (id: string) => Promise<unknown>;
type Table = Record<string, Run>;
type Store = { load: Run };

/** Passed-table cases: unmutated parameter tables stay quiet; local non-data writes and unread forms are marked `// unanalyzable`. */
export async function byKey(ids: string[], table: Table, kind: string) {
  for (const id of ids) await table[kind](id);
}

export async function orOwn(ids: string[], kind: string, table?: Table) {
  for (const id of ids) await (table ?? { trim })[kind](id);
}

export async function withDefault(ids: string[], kind: string, table: Table = { load }) {
  for (const id of ids) await table[kind](id);
}

export async function rest(...tasks: Run[]) {
  for (let at = 0; at < tasks.length; at += 1) await tasks[at]("a");
}

export async function copied(tasks: Run[]) {
  const queue = [...tasks, trim];
  for (let at = 0; at < queue.length; at += 1) await queue[at]("a");
}

export async function values(table: Table) {
  const all = Object.values(table);
  for (let at = 0; at < all.length; at += 1) await all[at]("a");
}

export async function merged(ids: string[], table: Table, kind: string) {
  const all = { ...table, trim };
  for (const id of ids) await all[kind](id);
}

export async function destructured({ tasks }: { tasks: Run[] }) {
  for (let at = 0; at < tasks.length; at += 1) await tasks[at]("a");
}

export async function options(given: { tasks: Run[] }) {
  for (let at = 0; at < given.tasks.length; at += 1) await given.tasks[at]("a");
}

export async function others({ first, ...table }: Table, ids: string[], kind: string) {
  for (const id of ids) await table[kind](id); // unanalyzable
  return first;
}

export async function hooks(plugins: Table[], hook: string) {
  for (const plugin of plugins) await plugin[hook]?.("a");
}

export async function named(plugins: Record<string, Table>, hook: string) {
  for (const [name, plugin] of Object.entries(plugins)) await plugin[hook]?.(name);
}

export async function inline(plugins: Table[], hook: string) {
  return Promise.all(plugins.map((plugin) => plugin[hook]?.("a")));
}

export async function entries(tasks: Run[]) {
  for (const [at, task] of tasks.entries()) await task[at as unknown as "call"]("a");
}

export async function pair(...[table, kind]: [Table, string]) {
  for (const id of [kind, kind.trim()]) await table[id](id); // unanalyzable
}

export async function member(ids: string[], run: Run, kind: "run") {
  const table = { run };
  for (const id of ids) await table[kind](id);
}

export async function byStore(ids: string[], stores: Record<string, Store>, kind: string) {
  for (const id of ids) await stores[kind].load(id);
}

export async function saveAll(rows: { save(): Promise<void> }[]) {
  for (let at = 0; at < rows.length; at += 1) await rows[at].save();
}

export async function nested(tree: { run: Run[]; children: (typeof tree)[] }, at: number): Promise<void> {
  for (const child of tree.children) await child.run[at]("a");
  for (const child of tree.children) await nested(child, at);
}

export async function computedKey(key: string, { [key]: table }: Record<string, Table>, ids: string[], kind: string) {
  for (const id of ids) {
    await table[kind](id); // unanalyzable
  }
}

export async function localInline(hook: string) {
  const plugins: Table[] = [{ load }];
  return Promise.all(
    plugins.map((plugin) => {
      return plugin[hook]?.("a"); // unanalyzable
    }),
  );
}

export async function localInlineClean(hook: string) {
  const plugins: Table[] = [{ trim }];
  return Promise.all(plugins.map((plugin) => plugin[hook]?.("a")));
}

export async function unknownInline(plugins: Table[], hook: string) {
  return plugins.reduce<unknown>(
    (acc, plugin) => {
      return plugin[hook]?.(String(acc)); // unanalyzable
    },
    "",
  );
}

export async function copiedPush(tasks: Run[]) {
  const queue = tasks.slice();
  queue.push(load);
  for (let at = 0; at < queue.length; at += 1) {
    await queue[at]("a"); // unanalyzable
  }
}

export async function copiedPushClean(tasks: Run[]) {
  const queue = tasks.slice();
  queue.push(trim);
  for (let at = 0; at < queue.length; at += 1) {
    await queue[at]("a");
  }
}

export async function defaultAssign(ids: string[], kind: string, table?: Table) {
  table ??= { load };
  for (const id of ids) {
    await table[kind](id); // unanalyzable
  }
}

export async function memberWrite(ids: string[], table: Table, kind: string) {
  table.extra = load;
  for (const id of ids) {
    await table[kind](id); // unanalyzable
  }
}

export async function pluginHandlers(plugins: { handlers: Table }[], hook: string) {
  for (const { handlers } of plugins) {
    await handlers[hook]?.("a");
  }
}

export async function pluginRest(plugins: { first: Run; [k: string]: Run }[], hook: string) {
  for (const { first, ...rest } of plugins) {
    await rest[hook]?.("a"); // unanalyzable
    void first;
  }
}

export async function nestedOptions(given: { queue: { tasks: Run[] } }) {
  for (let at = 0; at < given.queue.tasks.length; at += 1) {
    await given.queue.tasks[at]("a");
  }
}

export async function restWithLimit(limit: number, ...tasks: Run[]) {
  void limit;
  for (let at = 0; at < tasks.length; at += 1) {
    await tasks[at]("a");
  }
}

export async function runJob(job: { steps: Run[]; status: string }) {
  job.status = "running";
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function optionsDefault(options: { tasks: Run[]; limit?: number }) {
  options.limit ??= 5;
  for (let at = 0; at < options.tasks.length; at += 1) {
    await options.tasks[at]("a");
  }
}

export async function stateCounter(state: { tasks: Run[]; done: number }, job: { count: number }) {
  state.done += 1;
  job.count++;
  for (let at = 0; at < state.tasks.length; at += 1) {
    await state.tasks[at]("a");
  }
}

export async function stateNext(state: { tasks: Run[]; next: number }) {
  for (let at = 0; at < state.tasks.length; at += 1) {
    state.next = at + 1;
    await state.tasks[at]("a");
  }
}

export async function contextTimeout(
  context: { handlers: Table; timeout: number },
  ids: string[],
  kind: string,
) {
  context.timeout = 1000;
  for (const id of ids) {
    await context.handlers[kind](id);
  }
}

export async function loopJobStatus(jobs: { steps: Run[]; status: string }[]) {
  for (const job of jobs) {
    job.status = "running";
    for (let at = 0; at < job.steps.length; at += 1) {
      await job.steps[at]("a");
    }
  }
}

export async function destructuredSteps(job: { steps: Run[]; status: string }) {
  job.status = "running";
  const { steps } = job;
  for (let at = 0; at < steps.length; at += 1) {
    await steps[at]("a");
  }
}

export async function aliasedSteps(job: { steps: Run[]; status: string }) {
  job.status = "running";
  const steps = job.steps;
  for (let at = 0; at < steps.length; at += 1) {
    await steps[at]("a");
  }
}

export async function jobStepsWrite(job: { steps: Run[]; status: string }) {
  job.steps[0] = load;
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobAssignPlain(job: { steps: Run[]; status: string; note?: string }) {
  Object.assign(job, { status: "running", note: undefined });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobReflectPlain(job: { steps: Run[]; status: string }) {
  Reflect.set(job, "status", "x");
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobDefinePlain(job: { steps: Run[]; status: string }) {
  Object.defineProperty(job, "status", { value: "running" });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobReflectOtherKey(job: { steps: Run[]; extra?: Run }) {
  Reflect.set(job, "extra", load);
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobAssignDirty(job: { steps: Run[]; status: string }) {
  Object.assign(job, { steps: [load] });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobReflectDirty(job: { steps: Run[]; status: string }) {
  Reflect.set(job, "steps", [load]);
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobDefineDirty(job: { steps: Run[]; status: string }) {
  Object.defineProperty(job, "steps", { value: [load] });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function storeMethodWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  stores[kind].load = load;
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function jobDynamicPlain(job: Record<string, any>, key: string) {
  job[key] = "running";
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobDynamicDirty(job: Record<string, any>, key: string) {
  job[key] = load;
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobDefineManyPlain(job: { steps: Run[]; status: string }) {
  Object.defineProperties(job, { status: { value: "running" } });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}

export async function jobDefineManyDirty(job: { steps: Run[]; status: string }) {
  Object.defineProperties(job, { steps: { value: [load] } });
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function storeEntryStaticWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  stores.a = { load };
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function storeEntryDynamicWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  stores[kind] = { load };
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function storeTableAssignWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  Object.assign(stores, { a: { load } });
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function storeNamedAssignWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  Object.assign(stores.admin, { load });
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function storeNamedReflectWrite(ids: string[], stores: Record<string, Store>, kind: string) {
  Reflect.set(stores.admin, "load", load);
  for (const id of ids) {
    await stores[kind].load(id); // unanalyzable
  }
}

export async function storeEntryPlainWrite(ids: string[], stores: Record<string, any>, kind: string) {
  stores.a = { count: 0 };
  Object.assign(stores, { meta: { status: "running" } });
  Object.assign(stores.admin, { status: "running" });
  for (const id of ids) {
    await stores[kind].load(id);
  }
}

export async function jobStepsResetPush(job: { steps: Run[]; status: string }) {
  job.steps = [];
  job.steps.push(load);
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobStepsPush(job: { steps: Run[]; status: string }) {
  job.steps.push(load);
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a"); // unanalyzable
  }
}

export async function jobLogsResetPushPlain(job: { steps: Run[]; logs: string[] }) {
  job.logs = [];
  job.logs.push("ok");
  for (let at = 0; at < job.steps.length; at += 1) {
    await job.steps[at]("a");
  }
}
