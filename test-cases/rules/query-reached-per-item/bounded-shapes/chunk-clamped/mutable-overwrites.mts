declare function read(...args: unknown[]): Promise<string | undefined>;
const CAP = 500;

export async function independentOverwrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let key: string;
    key = ids[i];
    key = 'all';
    await read(chunk, key);
  }
}

export async function conditionalOverwrite(ids: string[], replace: boolean, reset: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let key = ids[i];
    if (replace) {
      key = 'all';
    }
    if (reset) key = 'none';
    await read(chunk, key);
  }
}

export async function compoundOverwrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let key = ids[i];
    key += 'all';
    await read(chunk, key);
  }
}

export async function filterReplacement(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { id: ids[i] };
    filter = { id: 'all' };
    filter.id = ids[i];
    await read(chunk, filter);
  }
}

export async function cleanReset(ids: string[], mutate: (obj: unknown) => void) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { id: ids[i] };
    filter = { id: 'all' };
    await read(chunk, filter);
  }
}

export async function aliasReset(ids: string[], mutate: (obj: unknown) => void) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { id: ids[i] };
    filter = { id: 'all' };
    const alias = filter;
    alias.id = ids[i];
    await read(chunk, filter);
  }
}

export async function escapeReset(ids: string[], mutate: (obj: unknown) => void) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { id: ids[i] };
    filter = { id: 'all' };
    mutate(filter);
    await read(chunk, filter);
  }
}

export async function destructureReset(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { id: ids[i] };
    filter = { id: 'all' };
    [filter.id] = [ids[i]];
    await read(chunk, filter);
  }
}

export async function fieldReset(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { status: 'open' };
    filter = { status: 'closed' };
    await read(chunk, filter.status);
  }
}

export async function fieldWrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { status: 'open' };
    filter = { status: 'closed' };
    filter.status = ids[i];
    await read(chunk, filter.status);
  }
}

export async function arrayDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { status: 'open' };
    filter = { status: 'closed' };
    [filter = { status: ids[i] }] = [];
    await read(chunk, filter.status);
  }
}

export async function shorthandDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { status: 'open' };
    filter = { status: 'closed' };
    ({ filter = { status: ids[i] } } = {});
    await read(chunk, filter);
  }
}

export async function independentDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let filter = { status: 'open' };
    filter = { status: 'closed' };
    [filter = { status: 'all' }] = [];
    await read(chunk, filter.status);
  }
}

export async function provided(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = 'all';
    [key = ids[i]] = ['active'];
    await read(chunk, key);
  }
}

export async function providedProperty(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = 'all';
    ({ key = ids[i] } = { key: 'active' });
    await read(chunk, key);
  }
}

export async function unknownSelection(ids: string[], value?: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = 'all';
    [key = ids[i]] = [value];
    await read(chunk, key);
  }
}

export async function undefinedProperty(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = 'all';
    ({ key = ids[i] } = { key: undefined });
    await read(chunk, key);
  }
}

export async function rhsFirst(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = 'active';
    [key = ids[i]] = [await read(chunk, key)];
    await read(chunk, key);
  }
}

export async function scalarDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let filter;
    [filter = { status: chunk[0] }] = [];
    await read(chunk);
  }
}

export async function scalarProperty(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let filter;
    ({ filter = { status: chunk[0] } } = {});
    await read(chunk);
  }
}

export async function scalarArgument(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let filter;
    [filter = { status: chunk[0] }] = [];
    await read(chunk, filter);
  }
}

export async function nestedDefault(ids: string[][]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let filter;
    ({ filter = { status: chunk[0] } } = {});
    await read(chunk);
  }
}

export async function batchDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let filter;
    [filter = { status: chunk }] = [];
    await read(chunk);
  }
}

export async function memberDefault(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const params = { filter: { status: 'active' } };
    [params.filter = { status: chunk[0] }] = [];
    await read(chunk, params);
  }
}

export async function localPattern(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let status: string;
    [{ status } = { status: chunk[0] }] = [];
    await read(chunk);
    await read(chunk, status);
  }
}

export async function mixedPattern(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const params = { key: '' };
    let status: string;
    [{ status, key: params.key } = { status: chunk[0], key: chunk[1] }] = [];
    await read(chunk);
  }
}

export async function unsupportedPattern(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let rest;
    [{ ...rest } = { status: chunk[0] }] = [];
    await read(chunk);
  }
}

export async function mutablePattern(ids: string[][]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let status: string[];
    [{ status } = { status: chunk[0] }] = [];
    await read(chunk);
  }
}

export async function renamedPattern(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let local: string;
    [{ status: local } = { status: chunk[0] }] = [];
    await read(chunk);
    await read(chunk, local);
  }
}

export async function arrayPattern(ids: string[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let first: string;
    [[first] = chunk] = [];
    await read(chunk, first);
  }
}
