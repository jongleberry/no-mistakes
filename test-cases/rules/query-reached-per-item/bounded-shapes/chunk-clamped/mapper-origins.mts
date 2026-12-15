declare function read(...args: unknown[]): Promise<void>;
declare const flag: boolean;
const CAP = 100;

export async function mapperResults(ids: string[], rows: { id: string; nested: { id: string } }[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      const key = flag ? (id = 'fixed') : id;
      return key;
    }));
    await read(chunk.map(id => {
      const key = flag && id;
      return key;
    }));
    await read(chunk.map(id => {
      const key = id === 'fixed' ? id : 'fixed';
      return key;
    }));
    await read(chunk.map((id, index) => {
      id = 'fixed';
      true && (id = String(index));
      return id;
    }));
    await read(chunk.map((id, index) => {
      id = 'fixed';
      false ? null : (id = String(index));
      return id;
    }));
    await read(chunk.map(id => {
      false || (id = 'fixed');
      return id;
    }));
    await read(chunk.map(id => {
      true ? (id = 'fixed') : null;
      return id;
    }));
  }
  for (let i = 0; i < rows.length; i += CAP) {
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      const orig = row;
      row = { ...row };
      row.id = 'fixed';
      return orig.id;
    }));
    await read(chunk.map(row => {
      const orig = row;
      row = { ...row };
      flag && (row.nested.id = 'fixed');
      return orig.nested.id;
    }));
    await read(chunk.map(row => {
      const orig = row;
      if (flag) row = { ...row };
      orig.id = 'fixed';
      return row.id;
    }));
    await read(chunk.map(row => {
      const orig = row;
      if (flag) row = { ...row };
      row.id = 'fixed';
      return orig.id;
    }));
    await read(chunk.map(row => {
      let alias = row;
      if (flag) alias = { ...row };
      alias.id = 'fixed';
      return row.id;
    }));
  }
}
