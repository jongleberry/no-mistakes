declare function read(...args: any[]): Promise<any>;
declare function getLimit(name: string): number;
const MAX_CHUNK = 500;

export async function callOperandViaBinding(ids: string[]) {
  const configured = getLimit('chunk');
  const CHUNK = Math.min(configured, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += CHUNK) await read(ids.slice(i, i + CHUNK));
}

export async function sliceBoundThenMapped(ids: string[]) {
  const configured = getLimit('chunk');
  const CHUNK = Math.min(configured, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += CHUNK) {
    const chunk = ids.slice(i, i + CHUNK);
    const indices = chunk.map((_, j) => i + j);
    await read(indices, chunk.map(r => JSON.stringify(r)));
  }
}

export async function callOperandDirect(ids: string[]) {
  const CHUNK = Math.min(getLimit('chunk'), MAX_CHUNK);
  for (let i = 0; i < ids.length; i += CHUNK) await read(ids.slice(i, i + CHUNK));
}

export async function sliceBoundDirect(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk);
  }
}

export async function sliceBoundThenSpread(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const params = [...chunk.map(function (id) { return id; })];
    await read([...params]);
    await read(...chunk);
  }
}

export async function controlIndexedChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk[0]);
    await read(chunk, chunk[0]);
  }
}

export async function controlShadowedChunk(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    {
      const chunk = other.slice(i, i + 1);
      await read(chunk);
    }
  }
}

export async function controlQueryInMapper(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(id => read(id)));
  }
}

export async function controlMapperUpdatesCounter(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(() => i++));
  }
}

export async function controlWrongSlice(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + 1);
    await read(chunk.map(id => id));
  }
}

export async function controlMutatedChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const [first] = ids;
    const chunk = ids.slice(i, i + MAX_CHUNK);
    chunk.length = 1;
    await read(chunk, first);
  }
}

export async function sliceMappedWithShadowedParameter(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(chunk => JSON.stringify(chunk)));
  }
}

export async function controlSplicedChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    chunk.splice(1);
    await read(chunk);
  }
}

declare function shrinkChunk(ids: string[]): void;
export async function controlEscapedChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    shrinkChunk(chunk);
    await read(chunk);
  }
}

export async function controlMappedWrapper(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read([chunk].map(group => group[0]));
  }
}

export async function controlIndexedLocal(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const first = chunk[0];
    await read(chunk, first);
  }
}

export async function controlSplicedAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const alias = chunk;
    alias.splice(1);
    await read(chunk);
  }
}

export async function controlMapperExposesSource(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map((id, _index, source) => {
      source.splice(1);
      return id;
    }));
  }
}

export async function controlMapperCapturesChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(chunk.map(id => {
      shrinkChunk(chunk);
      return id;
    }));
  }
}

declare function shrinkWrapped(params: string[][]): void;
export async function controlEscapedWrappedChunk(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const params = [chunk];
    shrinkWrapped(params);
    await read(chunk);
  }
}

export async function controlWrappedAfterSplice(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const params = [chunk];
    chunk.splice(1);
    await read(params);
  }
}

export async function controlMutableAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    let alias = chunk;
    alias.splice(1);
    await read(chunk);
  }
}

export async function controlAssignedAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    let alias: string[];
    alias = chunk;
    alias.splice(1);
    await read(chunk);
  }
}
