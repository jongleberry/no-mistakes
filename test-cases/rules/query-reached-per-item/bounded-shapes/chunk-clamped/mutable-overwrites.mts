declare function read(...args: unknown[]): Promise<void>;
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
