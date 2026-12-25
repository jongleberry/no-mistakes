import { load, trim } from "./load";

type Run = (id: string) => Promise<unknown>;
type Table = Record<string, Run>;
type Store = { load: Run };

/** No line of this file is reported: the tables are parameters. */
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
  for (const id of ids) await table[kind](id);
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
  for (const id of [kind, kind.trim()]) await table[id](id);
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
