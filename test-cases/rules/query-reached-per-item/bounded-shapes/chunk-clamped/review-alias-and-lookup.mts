declare function read(...args: unknown[]): Promise<void>;
const CAP = 500;

export async function mapperAliasWrite(rows: { id: string }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const start = i;
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      const alias = row;
      const reference = alias;
      reference.id = rows[start].id;
      return row.id;
    }));
    await read(chunk.map(row => {
      const alias = row;
      const id = row.id;
      alias.id = rows[start].id;
      return id;
    }));
  }
}

export async function localFilterAliasWrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const filter = { key: '' };
    const alias = filter;
    const reference = alias;
    reference.key = ids[i];
    await read(chunk, filter);
  }
}

export async function independentFilterAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const filter = { key: '' };
    const alias = filter;
    alias.key = 'all';
    await read(chunk, filter);
  }
}

export async function includesBeforeLoop(source: string[]) {
  const ids = [...source];
  if (!ids.includes('required')) return;
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function replacedSliceBeforeLoop(source: string[]) {
  const ids = [...source];
  if (!ids.includes('required')) return;
  ids.slice = start => [ids[start ?? 0]];
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

declare function alterArray(ids: string[]): string;

export async function lookupArgumentEscapesArray(source: string[]) {
  const ids = [...source];
  if (!ids.includes(alterArray(ids))) return;
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}
