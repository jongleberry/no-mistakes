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
