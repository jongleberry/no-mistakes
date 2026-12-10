import sql from 'sql-template-strings';
import { enqueueChunk } from './queue-target.mjs';

declare function read(...args: unknown[]): Promise<unknown>;
declare function stage(values: string[]): Promise<void>;
const CAP = 500;

export async function mapperLocalShadow(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      const chunk = id.trim();
      return chunk;
    }));
  }
}

export async function controlMapperCapture(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => id + chunk[0]));
  }
}

export async function controlAssignedElement(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let first: string;
    first = ids[i];
    await read(chunk, first);
  }
}

export async function controlPropertyEscape(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const box = { chunk };
    await stage(box.chunk);
    await read(chunk);
  }
}

export async function batchQueryAndSingleEnqueue(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const tagControl = 'SELECT';
    await read(sql`SELECT ${tagControl}, * FROM UNNEST(${chunk})`);
    await enqueueChunk(chunk);
  }
}
