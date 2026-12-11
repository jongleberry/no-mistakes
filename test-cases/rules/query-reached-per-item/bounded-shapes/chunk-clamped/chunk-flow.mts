declare function read(...args: unknown[]): Promise<unknown>;
declare function stage(value: string[]): Promise<void>;
declare function stageWrapped(value: string[][]): Promise<void>;
const MAX_CHUNK = 500;

export async function controlSpreadBatchTuple(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await read(...[chunk]);
    await read(chunk);
  }
}

export async function controlBranchBatch(ids: string[], archived: boolean) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    if (archived) {
      await read(chunk, 'archived');
    } else {
      await read(chunk, 'active');
    }
    await read(chunk);
  }
}

export async function copyBatch(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    await stage([...chunk]);
    const copy = [...chunk];
    await stage(copy);
    await read(chunk);
  }
}

export async function controlCopyContainingBatch(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const wrapped = [chunk];
    const copy = [...wrapped];
    await stageWrapped(copy);
    await read(chunk);
  }
}

export async function controlCaptureCounterSnapshot(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const start = i;
    await read(chunk.map((_, index) => start + index));
    await read(start);
  }
}

export async function mappedCopy(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const copy = [...chunk.map(chunk => JSON.stringify(chunk))];
    await stage(chunk);
    await read(copy);
  }
}

export async function controlRepeatedCounterSnapshot(ids: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    const start = i;
    await read(chunk.map(() => ids[start]));
    await read(chunk);
  }
}

export async function controlCallbackMutatesChunk(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    other.map(() => chunk.splice(1));
    await read(chunk);
  }
}

export async function callbackReadsChunk(ids: string[], other: string[]) {
  for (let i = 0; i < ids.length; i += MAX_CHUNK) {
    const chunk = ids.slice(i, i + MAX_CHUNK);
    other.map(() => chunk.slice(0).length + chunk.length);
    await read(chunk);
  }
}
