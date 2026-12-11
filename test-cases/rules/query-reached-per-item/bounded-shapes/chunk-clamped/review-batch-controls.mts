import { SQL as sqlTag } from 'sql-template-strings';

declare function read(...args: unknown[]): Promise<void>;
declare function audit(id: string): void;
declare function sliceFirst(start?: number): string[];
const CAP = 500;
const tag = sqlTag;

export async function mapperResult(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      audit(id);
      return ids[i];
    }));
    await read(chunk.map(id => (audit(id), ids[i])));
    await read(chunk.map(id => {
      audit(id);
      return id.trim();
    }));
    await read(chunk.map((id, index) => id.trim() + index));
  }
}

export async function carriedBinding(ids: string[]) {
  let previous: string | undefined;
  let carried: string | undefined;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk, carried);
    carried = previous;
    previous = ids[i];
  }
}

export async function destructuringWrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    let first: string;
    [first] = [ids[i]];
    await read(ids.slice(i, i + CAP), first);
    let second: string;
    ({ second } = { second: ids[i] });
    await read(ids.slice(i, i + CAP), second);
  }
}

export async function trustedArrayAlias(ids: string[]) {
  const rows = ids;
  const local = rows;
  for (let i = 0; i < local.length; i += CAP) {
    await read(local.slice(i, i + CAP));
  }
}

export async function patchedArrayAlias(ids: string[]) {
  const rows = ids;
  ids.slice = (start = 0) => [ids[start]];
  for (let i = 0; i < rows.length; i += CAP) {
    await read(rows.slice(i, i + CAP));
  }
}

export async function patchedSiblingAlias(ids: string[]) {
  const rows = ids;
  const sibling = ids;
  for (let i = 0; i < rows.length; i += CAP) {
    sibling.slice = sliceFirst;
    await read(rows.slice(i, i + CAP));
  }
}

export async function literalSpread(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const second = ids.slice(i, i + CAP);
    const third = ids.slice(i, i + CAP);
    const fourth = ids.slice(i, i + CAP);
    await read('query', ...[chunk]);
    await read(...['query'], ...[second]);
    await read([...['query'], ...[third]]);
    await read(...other, ...[fourth]);
  }
}

export async function importedTagAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT unnest(${chunk}::text[])`);
  }
}

export async function shadowedTagAlias(ids: string[], sqlTag: typeof tag) {
  const shadowed = sqlTag;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(shadowed`SELECT unnest(${chunk}::text[])`);
  }
}

export async function shadowedLocalWrite(ids: string[]) {
  const filter = { key: 'all' };
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP), filter);
    {
      const filter = { key: 'all' };
      filter.key = ids[i];
    }
  }
}

export async function nestedMapperReturns(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      const nested = [id].map(function (value) {
        if (value) return value.trim();
        return value;
      });
      let suffix = '';
      suffix = nested[0];
      return id + suffix;
    }));
    await read(chunk.map(id => {
      const nested = [id].map(value => {
        return value.trim();
      });
      return id + nested[0];
    }));
  }
}

export async function mapperProjections(ids: { id?: string }[], unrelated: { id: string }) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(row => {
      const { id, ...rest } = row;
      return { id, rest };
    }));
    await read(chunk.map(row => {
      const { id } = unrelated;
      audit(row.id ?? '');
      return id;
    }));
    await read(chunk.map(row => {
      const { id = ids[i].id } = row;
      return id;
    }));
    await read(chunk.map(row => {
      const { id } = { id: unrelated.id, marker: row.id };
      return id;
    }));
  }
}

export async function mapperTupleProjection(ids: [string, ...string[]][]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(row => {
      const [id, ...rest] = row;
      return id + rest.length;
    }));
  }
}

export async function mapperFallback(ids: (string | null)[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      if (id === null) return 'unknown';
      return id.trim();
    }));
    await read(chunk.map(id => id === null ? 'unknown' : id.trim()));
    await read(chunk.map(id => {
      if (id === null) return ids[i];
      return id.trim();
    }));
    await read(chunk.map(id => {
      if (id === null) return 'unknown';
      else return null;
    }));
  }
}

export async function shadowedSharedWrite(ids: string[], requestFilter: { key: string }) {
  const filter = requestFilter;
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP), filter);
    {
      const filter = requestFilter;
      const alias = filter;
      alias.key = ids[i];
    }
  }
}

export async function mapperReassignment(rows: { id: string }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const start = i;
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      row = rows[start];
      const { id } = row;
      return id;
    }));
    await read(chunk.map(row => {
      const { id } = row;
      row = rows[start];
      return id;
    }));
  }
}

export async function mapperEquality(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      if (id === 'unknown') return id;
      else return 'unknown';
    }));
    await read(chunk.map(id => {
      if ('unknown' !== id) return id.trim();
      else return id;
    }));
    await read(chunk.map(id => {
      if (!id) return 'unknown';
      return id.trim();
    }));
    await read(chunk.map(id => {
      if (id.length > 0) return id;
      else return 'unknown';
    }));
  }
}

export async function mapperConditionalFallback(ids: (string | null)[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => id === null ? ids[i] : id.trim()));
    await read(chunk.map(id => id !== null ? id.trim() : id));
    await read(chunk.map(id => id === null ? id : null));
  }
}

export async function mapperPropertyOverwrite(rows: { id: string }[]) {
  for (let i = 0; i < rows.length; i += CAP) {
    const start = i;
    const chunk = rows.slice(i, i + CAP);
    await read(chunk.map(row => {
      row.id = rows[start].id;
      return row.id;
    }));
    await read(chunk.map(row => {
      const { id } = row;
      row.id = rows[start].id;
      return id;
    }));
  }
}
