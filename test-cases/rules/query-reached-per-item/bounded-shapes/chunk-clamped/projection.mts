declare function read(...args: unknown[]): Promise<void>;
declare function audit(id: number): void;
declare function stage(value: unknown): number;

export async function scalar(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    switch (mode) {
      case 'audit':
        const [first] = chunk;
        audit(first);
        break;
    }
    await read(chunk);
  }
}

export async function scalarItem(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    await read(chunk, first);
  }
}

export async function wrapper(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const box = [chunk];
    const [alias] = box;
    alias.splice(1);
    await read(chunk);
  }
}

export async function indexAlias(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const box = [chunk];
    const alias = box[0];
    alias.splice(1);
    await read(chunk);
  }
}

export async function propertyAlias(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const box = { chunk };
    const alias = box.chunk;
    alias.push(1);
    await read(chunk);
  }
}

export async function branch(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    mode ? stage(chunk) : await read(chunk);
    await read(chunk);
  }
}

export async function write(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    if (mode) chunk.length = 1;
    else await read(chunk);
    await read(chunk);
  }
}

export async function before(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    await read(chunk);
    chunk.length = 1;
    await read(chunk);
  }
}

export async function lookup(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(id => chunk.includes(id));
    await read(chunk);
  }
}

export async function sideEffect(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(() => chunk.includes(stage(chunk)));
    await read(chunk);
  }
}

export async function mutate(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(() => chunk.splice(1));
    await read(chunk);
  }
}

export async function copy(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(() => chunk.slice(0).pop());
    await read(chunk);
  }
}

export async function shadow(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(() => { const chunk = [1]; return chunk.pop(); });
    await read(chunk);
  }
}

export async function rest(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map((...chunk) => chunk.pop());
    await read(chunk);
  }
}

export async function sentinel(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = ids[i];
    key = -1;
    await read(chunk, key);
  }
}

export async function negative(ids: number[], other: number[], mode: string) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = ids[i];
    key = -ids[i];
    await read(chunk, key);
  }
}

export async function callbackWrite(ids: number[], other: number[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    other.map(() => { chunk.length = 1; });
    await read(chunk);
  }
}

export async function fallbackAlias(ids: number[][]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [alias = chunk] = chunk;
    alias.splice(1);
    await read(chunk);
  }
}

export async function mutableKey(ids: number[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = ids[i];
    await read(chunk, key);
  }
}

export async function independentKey(ids: number[], flag: boolean) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    let key = flag;
    await read(chunk, key);
  }
}

export async function mutableProjection(ids: number[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const box = { chunk };
    let alias = box.chunk;
    alias.splice(1);
    await read(chunk);
  }
}

export async function destructuredWrite(ids: number[]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    [chunk.length] = [1];
    await read(chunk);
  }
}

export async function nestedMutation(ids: number[][]) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    first.splice(1);
    await read(chunk);
  }
}

export async function generic(ids: Array<number>) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    audit(first);
    await read(chunk);
  }
}

export async function readonlyGeneric(ids: ReadonlyArray<number>) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    audit(first);
    await read(chunk);
  }
}

export async function genericItem(ids: Array<number>) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    await read(chunk, first);
  }
}

export async function nestedGeneric(ids: ReadonlyArray<number[]>) {
  for (let i = 0; i < ids.length; i += 10) {
    const chunk = ids.slice(i, i + 10);
    const [first] = chunk;
    first.push(i);
    await read(chunk);
  }
}

namespace Shadow {
  type Array<T> = T[][];

  export async function shadowed(ids: Array<number>) {
    for (let i = 0; i < ids.length; i += 10) {
      const chunk = ids.slice(i, i + 10);
      const [first] = chunk;
      stage(first);
      await read(chunk);
    }
  }
}
