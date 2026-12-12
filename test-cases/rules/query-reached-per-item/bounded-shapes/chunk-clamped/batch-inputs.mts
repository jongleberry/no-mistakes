declare function read(...args: unknown[]): Promise<void>;
const CAP = 32;

type Earlier = ReadonlyArray<string>;

export async function earlier(ids: Earlier) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function later(ids: Later) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

type Later = ReadonlyArray<string>;

export function shadow() {
  async function custom(ids: Local) {
    for (let i = 0; i < ids.length; i += CAP) {
      await read(ids.slice(i, i + CAP));
    }
  }
  type Local = ReadonlyArray<string>;
  type ReadonlyArray<T> = { length: number; slice(start: number, end: number): T[] };
  return custom;
}

export async function copy(input: string[]) {
  let ids = [...input];
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
  ids = input;
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function labels(rows: { active: boolean }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active ? 'active' : 'inactive'));
    await read(chunk.map(row => row.active ? 'active' : 'active'));
    await read(chunk.map(row => row.active ? 'active' : rows[i].active));
    await read(chunk.map(row => row.active ? 1 : 0));
    await read(chunk.map(row => row.active ? true : false));
    await read(chunk.map(row => row.active ? 1n : 0n));
    await read(chunk.map(row => row.active ? null : null));
    await read(chunk.map(row => row.active ? null : 0));
    await read(chunk.map(row => row.active ? `yes` : `no`));
    await read(chunk.map(row => row.active ? `yes` : 'yes'));
  }
}

export async function replacedCapture(input: string[]) {
  let ids = [...input];
  async function run() {
    for (let i = 0; i < ids.length; i += CAP) {
      await read(ids.slice(i, i + CAP));
    }
  }
  ids = Object.assign([...input], { slice: (start: number) => [input[start]] });
  await run();
}
