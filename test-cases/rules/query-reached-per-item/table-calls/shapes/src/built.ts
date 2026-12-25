import { read } from "@example/db";
import { label } from "./store";

type Run = (id: string) => unknown;

declare function rows(): string[];

function* turns(id: string) {
  yield id;
}

const lists = {
  map(make: (id: string) => Run) {
    return [make("a"), read];
  },
};

/** Arrays that a call builds from functions that the code shows. */
export async function built(ids: string[], at: number) {
  const reads = ids.map((id) => () => read(id));
  const labels = ids.map((id) => () => label(id));
  const cleanCopy = [...labels, label];
  const copy = [...labels, ...reads];
  const pushed: Run[] = [];
  const plain: Run[] = [];
  for (const id of ids) {
    pushed.push(() => read(id));
    plain.unshift(() => label(id));
  }
  for (const id of ids) {
    reads[at](id); // reported
    labels[at](id);
    pushed[at](id); // reported
    plain[at](id);
    reads.slice(1)[at](id); // reported
    labels.filter(Boolean)[at](id);
    Object.values({ item: read })[at](id); // reported
    Object.values({ item: label })[at](id);
    Array.from(reads)[at](id); // reported
    Array.from(labels)[at](id);
    cleanCopy[at](id);
    copy[at](id); // reported
  }
}

/** Arrays whose functions are not shown. */
export async function notShown(ids: string[], at: number, more: Run[]) {
  const later = ids.map(async (id) => () => label(id));
  const generated = ids.map(turns);
  const imported = rows().map(label as never) as unknown as Run[];
  const other = lists.map((id) => () => id);
  const copies = Array.from(ids, (id) => () => label(id));
  const cut: Run[] = [label];
  cut.splice(0, 1, read);
  const grown: Run[] = [label];
  grown.push(...more);
  for (const id of ids) {
    (later as unknown as Run[])[at](id); // reported
    (generated as unknown as Run[])[at](id); // reported
    imported[at](id); // reported
    other[at](id); // reported
    copies[at](id); // reported
    cut[at](id); // reported
    grown[at](id); // reported
  }
}

/** The default is written in the helper, so it is judged there. */
export async function ownDefault({ tasks = [read] }: { tasks?: Run[] }, ids: string[], at: number) {
  for (const id of ids) tasks[at](id); // reported
}

export async function cleanDefault({ tasks = [label] }: { tasks?: Run[] }, ids: string[], at: number) {
  for (const id of ids) tasks[at](id);
}

export async function parts(ids: string[], given: Record<string, Run>, kind: string) {
  const reached = { ...given, item: read };
  const inherited = { ...given, __proto__: { item: read } };
  const computed = { ...given, [`${kind}s`]: read };
  const added = [...Object.values(given)];
  added.push(read);
  const changed = { ...given };
  changed.item = read;
  for (const id of ids) {
    reached[kind](id); // reported
    inherited[kind](id); // reported
    computed[kind](id); // reported
    added[ids.length](id); // reported
    changed[kind](id); // reported
  }
}
