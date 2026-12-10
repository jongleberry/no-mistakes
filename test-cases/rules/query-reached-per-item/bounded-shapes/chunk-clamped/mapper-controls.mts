declare function read(...args: unknown[]): Promise<void>;
const CAP = 500;

export async function functionExpressionMapper(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk.map(function (id: string) {
      return id.trim();
    }));
    await read(chunk.map(() => 'constant'));
  }
}

export async function initializedItemAndDestructuring(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    let first = ids[i];
    first = ids[i + 1];
    await read(chunk, first);
    const [head] = chunk;
    await read(chunk, head);
  }
}
