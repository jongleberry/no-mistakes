declare function read(...args: unknown[]): Promise<unknown>;
declare function customSlice(start: number, end: number): string[];
const CAP = 500;

export async function batchWithElementWrite(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
    ids[0] = 'updated';
  }
}

export async function controlSliceReplacement(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
    ids.slice = customSlice;
  }
}

export function mapOutsideAChunkLoop(ids: string[]) {
  return ids.map(id => id.trim());
}

export function mapAfterFirst(ids: string[]) {
  for (let i = 1; i < ids.length; i += CAP) {
    ids.slice(i, i + CAP).map(id => id.trim());
  }
}

export async function groupedEnd(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, (i + CAP));
    await read(chunk);
  }
}
