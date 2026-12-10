import type { ReadonlyArray } from './chunk-adapter.mjs';
import { type Array } from './chunk-adapter.mjs';

declare function read(...args: unknown[]): Promise<unknown>;
declare function loadIds(): Promise<string[]>;
const CAP = 500;

export async function typedLocalBatch() {
  const ids: string[] = await loadIds();
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk);
  }
}

export async function controlDeclarationTypeImport(ids: ReadonlyArray<string>) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk);
  }
}

export async function controlSpecifierTypeImport(ids: Array<string>) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk);
  }
}

export async function tagImportedAfterFunction(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(sql`SELECT unnest(${chunk}::text[])`);
  }
}

export async function controlMutableElement(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let first = ids[i];
    await read(chunk, first);
  }
}

export async function controlConditionalAlias(ids: string[], other: string[], useChunk: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const alias = useChunk ? chunk : other;
    alias.splice(1);
    await read(chunk);
  }
}

export async function mapperReadsOuterParameter(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(id => {
      { const id = 'inner'; void id; }
      return id;
    }));
  }
}

import sql from 'sql-template-strings';

declare function stage(value: unknown[]): Promise<void>;

export async function conditionalAliasSpread(ids: string[], other: string[], useChunk: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const alias = useChunk ? chunk : other;
    await stage([...alias]);
    await read(chunk);
  }
}

export async function controlConditionalNestedSpread(ids: string[], other: string[], useChunk: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const alias = useChunk ? [chunk] : [other];
    await stage([...alias]);
    await read(chunk);
  }
}
