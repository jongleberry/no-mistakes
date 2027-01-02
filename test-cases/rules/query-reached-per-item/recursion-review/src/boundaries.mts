import { read, write } from "@data-stores/psql";

type Node = { leaf: boolean; child?: Node; kids: Node[] };

export async function crawl(node: Node): Promise<void> {
  await Promise.all(
    node.kids.map(async (kid) => {
      if (!kid.leaf) return crawl(kid);
    }),
  );
  await write("UPDATE items SET seen = true");
}

export async function member(done: boolean): Promise<void> {
  await write("UPDATE items SET seen = true");
  const state = { done: false };
  if (!done) return member(state.done);
}

export async function binary(step: number): Promise<void> {
  await read("SELECT 1");
  const next = 1;
  if (step === 0) return binary(next - 1);
}

export async function property(opts: { flag: boolean }): Promise<void> {
  opts.flag = true;
  if (opts.flag) {
    await read("SELECT 1");
    return property({ flag: false });
  }
}

export async function elseIf(node: Node): Promise<void> {
  if (node.leaf) await write("UPDATE items SET seen = true");
  else if (node.child) await elseIf(node.child);
}

export async function nested(node: Node): Promise<void> {
  if (node.leaf) await write("UPDATE items SET seen = true");
  else {
    if (node.child) return nested(node.child);
    else return;
  }
}

export async function reassigned(done: boolean): Promise<void> {
  await read("SELECT 1");
  if (!done) {
    done = true;
    return reassigned(done);
  }
}

let count = 0;
export async function partial(flag: boolean): Promise<void> {
  if (flag && count++ === 0) {
    await read("SELECT 1");
    return partial(true);
  }
}

export async function sibling(n: number): Promise<void> {
  await read("SELECT 1");
  if (n === 1) await sibling(1);
  if (n === 2) await sibling(0);
}

export async function overwritten(cursor: string, page: number): Promise<void> {
  if (page >= 5) return;
  const result = await read("SELECT id FROM items WHERE id > $1 LIMIT 20", [cursor]);
  result.next = cursor;
  if (!result.next) return;
  return overwritten(result.next, page + 1);
}

async function invoke(fn: () => Promise<void>) {
  await fn();
}

export async function callbackReturn(node: Node): Promise<void> {
  await invoke(async () => {
    if (node.child) return callbackReturn(node.child);
  });
  await write('UPDATE items SET seen = true');
}
