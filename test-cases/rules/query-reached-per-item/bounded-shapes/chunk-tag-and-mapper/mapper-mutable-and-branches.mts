declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

export async function mutableParameterNormalization(ids: (string | null)[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      if (id === null) return 'unknown';
      id = id.trim();
      return id;
    }));
    await read(chunk.map(id => {
      if (id === null) return 'unknown';
      id = id.trim();
      id = id.toLowerCase();
      return id;
    }));
    await read(chunk.map(id => {
      if (id === null) return 'unknown';
      return (id = id.trim());
    }));
    await read(chunk.map(id => {
      id = id ?? 'unknown';
      return id;
    }));
    await read(chunk.map(id => {
      id = id === null ? 'unknown' : id.trim();
      return id;
    }));
  }
}

export async function mutableParameterControls(rows: { id: string }[], ids: string[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const start = i;
    const rowChunk = rows.slice(i, i + CAP);
    await read(rowChunk.map(row => {
      row = rows[start];
      const { id } = row;
      return id;
    }));
    await read(rowChunk.map(row => {
      row.id = 'constant';
      return row.id;
    }));
    await read(rowChunk.map(row => {
      row = { ...row };
      row.id = 'fixed';
      return row.id;
    }));
    await read(rowChunk.map(row => {
      row = { ...row };
      const alias = row;
      alias.id = 'fixed';
      return row.id;
    }));
    await read(rowChunk.map(row => {
      row = { ...row };
      let alias = row;
      alias.id = 'fixed';
      return row.id;
    }));
    await read(rowChunk.map((row, index: unknown) => {
      index = row;
      row.id = 'fixed';
      return (index as { id: string }).id;
    }));
  }
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      id = 'unknown';
      return id;
    }));
    await read(chunk.map(id => {
      id = id.trim();
      id = 'fixed';
      return id;
    }));
    await read(chunk.map(id => {
      id = id === 'x' ? 'a' : 'a';
      return id;
    }));
  }
}

export async function exclusiveBranchProvenance(
  ids: (string | null)[],
  rows: { id: string | null }[],
  flag: boolean,
) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      if (!id) {
        id = 'unknown';
        return 'unknown';
      } else {
        return id;
      }
    }));
    await read(chunk.map(id => {
      if (!id) {
        id = 'unknown';
        return 'unknown';
      }
      return id;
    }));
    await read(chunk.map(id => {
      if (id) {
        id = id.trim();
      }
      return id;
    }));
    await read(chunk.map(id => {
      if (id) {
        id = id.trim();
      } else {
        id = 'unknown';
        return 'unknown';
      }
      return id;
    }));
    await read(chunk.map(id => {
      if (!id) {
        id = 'unknown';
      }
      return id;
    }));
    await read(chunk.map(id => {
      if (id) {
        id = id.trim();
      } else {
        id = 'unknown';
      }
      return id;
    }));
    await read(chunk.map(id => {
      if (!id) {
        id = 'unknown';
        if (flag) return 'unknown';
      }
      return id;
    }));
    await read(chunk.map((id, index) => {
      id = 'fixed';
      flag && (id = `${index}`);
      return id;
    }));
    await read(chunk.map((id, index) => {
      id = 'fixed';
      flag ? (id = `${index}`) : null;
      return id;
    }));
    await read(chunk.map(id => {
      const result = flag ? (id = 'fixed') : id;
      return result;
    }));
    await read(chunk.map(id => {
      const result = flag ? id?.trim() : id?.toLowerCase();
      return result;
    }));
    await read(chunk.map(id => {
      const key = id === null ? 'unknown' : id.trim();
      return key;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      if (!row.id) {
        row.id = 'unknown';
        return 'unknown';
      }
      return row.id;
    }));
    await read(chunk.map(row => {
      if (!row.id) {
        row.id = 'unknown';
      }
      return row.id;
    }));
  }
}
