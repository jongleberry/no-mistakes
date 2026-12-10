import sql from 'sql-template-strings';
import { importedAdapter, makeAdapter } from './chunk-adapter-barrel.mjs';

declare function read(...args: unknown[]): Promise<unknown>;
declare function stage(value: { chunk: string[] }): Promise<void>;
declare function unknownTag(parts: TemplateStringsArray, ...values: unknown[]): unknown;
declare function limit(): number;
const MAX_CHUNK = 500;

export async function taggedBatch(ids: ReadonlyArray<string>, group: string) {
  const size = Math.min(limit(), MAX_CHUNK);
  for (let i = 0; i < ids.length; i += size) {
    const chunk = ids.slice(i, i + size);
    const indices = chunk.map((_, offset) => i + offset);
    await read(sql`INSERT INTO example SELECT ${group}, * FROM UNNEST(${indices}::int[], ${chunk.map(id => JSON.stringify(id))}::jsonb[])`);
  }
}

export async function controlUnresolvedTag(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(unknownTag`SELECT ${chunk}`);
  }
}

export async function controlTaggedElement(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(sql`SELECT ${chunk}, ${chunk[0]}`);
  }
}

export async function controlFixedMapper(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(() => ids[0]));
    await read(chunk.map((id) => { { const id = ids[i]; return id; } }));
    await read(chunk);
  }
}

export async function copyAndLength(ids: readonly string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    chunk.slice(0);
    await read(ids.slice(i, i + MAX_CHUNK), chunk.length);
  }
}

export async function literalArrayBatch() {
  const ids = ['a', 'b'];
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk);
  }
}

export async function controlSliceArguments(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    chunk.slice(chunk.splice(1).length);
    await read(chunk);
  }
}

export async function controlObjectEscape(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const box = { chunk };
    await stage({ ...box });
    await read(chunk);
  }
}

export async function controlDestructuredElement(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const [first] = chunk;
    await read(chunk, first);
  }
}

export async function controlAdapter() {
  for (let i = 0; i < importedAdapter.length; i += MAX_CHUNK) {
    const chunk = importedAdapter.slice(i, i + MAX_CHUNK);
    await read(chunk);
  }
}

export async function controlAdapterFactory() {
  const source = makeAdapter();
  for (let i = 0; i < source.length; i += MAX_CHUNK) {
    const chunk = source.slice(i, i + MAX_CHUNK);
    await read(chunk);
  }
}

declare function inTransaction(body: (tx: unknown) => Promise<void>): Promise<void>;

export async function taggedTransaction(ids: string[]) {
  const size = Math.min(limit(), MAX_CHUNK);
  await inTransaction(async tx => {
    for (let i = 0; i < ids.length; i += size) {
      const chunk = ids.slice(i, i + size);
      const indices = chunk.map((_, offset) => i + offset);
      await read(sql`INSERT INTO example SELECT * FROM UNNEST(${indices}::int[], ${chunk.map(id => JSON.stringify(id))}::jsonb[])`, { tx });
    }
  });
}

export async function consecutiveChunkLoops(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    await read(ids.slice(i, i + MAX_CHUNK));
  }
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    await read(ids.slice(i, i + MAX_CHUNK));
  }
}

declare function alterArray(ids: string[]): number;

export async function controlSliceArgumentEscapesInput(ids: string[]) {
  ids.slice(alterArray(ids));
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    await read(ids.slice(i, i + MAX_CHUNK));
  }
}

export async function controlTypeOnlyMapper(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(id => {
      const value: typeof id = ids[0];
      return value;
    }));
  }
}
