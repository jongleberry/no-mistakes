declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

type Row = { id: string; active: boolean; query: { limit: number } };
export async function project(rows: Row[], enabled: boolean, other: Row) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      const options = { query: { limit: 0 } };
      options.query.limit = 10;
      return row.id;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      const options = { ...row };
      options.query.limit = 10;
      return row.query.limit;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      if (enabled) {
        const original = row;
        if (!original.id) throw new Error('missing ID');
      }
      return row.id;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      let receiver = other;
      if (enabled) receiver = row;
      receiver.id = 'fixed';
      return row.id;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? 'yes' : 'no'));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? 'yes' : 'yes'));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => row.active && enabled ? other.id : 'no'));
  }
}

export async function shadowed(rows: Row[], Error: new (message: string) => unknown) {
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      if (!row.id) throw new Error('missing ID');
      return row.id;
    }));
  }
}
