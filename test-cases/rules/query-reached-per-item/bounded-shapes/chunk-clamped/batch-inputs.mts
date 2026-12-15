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

export async function aliasCopy(input: string[]) {
  let ids = [...input];
  const rows = ids;
  for (let i = 0; i < rows.length; i += CAP) {
    await read(rows.slice(i, i + CAP));
  }
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
  rows.slice = (start = 0) => [input[start]];
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function membership(input: string[]) {
  let ids = [...input];
  if (!ids.includes('required')) return;
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function nestedRead(input: string[]) {
  let ids = [...input];
  function first() {
    return ids.slice(0, 1);
  }
  first();
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function hoistedWriter(input: string[]) {
  let ids = [...input];
  replace();
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
  function replace() {
    ids = Object.assign([...input], { slice: (start: number) => [input[start]] });
  }
}

const key = "run";
export async function computedCapture(input: string[]) {
  let ids = [...input];
  const methods = {
    async [key]() {
      for (let i = 0; i < ids.length; i += CAP) {
        await read(ids.slice(i, i + CAP));
      }
    },
    [key + 'Fn']: async function () {
      for (let i = 0; i < ids.length; i += CAP) {
        await read(ids.slice(i, i + CAP));
      }
    },
  };
  ids = Object.assign([...input], { slice: (start: number) => [input[start]] });
  await methods[key]();
  await methods[key + 'Fn']();
}

export async function branchLabels(rows: { active: boolean }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      if (row.active) return 'active';
      else return 'inactive';
    }));
    await read(chunk.map(row => {
      if (row.active) return 'active';
      else return 'active';
    }));
    await read(chunk.map(row => {
      if (row.active) return 'active';
      else return rows[i].active;
    }));
    await read(chunk.map(row => {
      if (row.active) return 'active';
    }));
  }
}

type Settings = { limit: number };
declare function change(settings: Settings): void;

export async function settingsShared(ids: string[]) {
  const settings = { limit: 32 };
  const profiles = { 'api.example': settings, api: { example: settings } };
  for (let i = 0; i < ids.length; i += Math.min(profiles['api.example'].limit, CAP)) {
    await read(ids.slice(i, i + Math.min(profiles['api.example'].limit, CAP)));
    change(profiles.api.example);
  }
}

export async function settingsSeparate(ids: string[]) {
  const first = { limit: 32 };
  const second = { limit: 32 };
  const profiles = { 'api.example': first, api: { example: second } };
  for (let i = 0; i < ids.length; i += Math.min(profiles['api.example'].limit, CAP)) {
    await read(ids.slice(i, i + Math.min(profiles['api.example'].limit, CAP)));
    change(profiles.api.example);
  }
}

export async function settingsUnknown(ids: string[], profiles: { 'api.example': Settings; api: { example: Settings } }) {
  for (let i = 0; i < ids.length; i += Math.min(profiles['api.example'].limit, CAP)) {
    await read(ids.slice(i, i + Math.min(profiles['api.example'].limit, CAP)));
    change(profiles.api.example);
  }
}

export async function guardedLabels(rows: { active: boolean; deleted: boolean }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      if (!row.deleted) {
        if (row.active) return 'active';
        else return 'inactive';
      }
    }));
    await read(chunk.map(function (row) {
      if (!row.deleted) return row.active ? 'active' : 'inactive';
    }));
  }
}

export async function capturedIndex(input: string[]) {
  let ids = [...input];
  update();
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
  function update() {
    ids[0] = 'updated';
  }
}
