import sql from 'sql-template-strings';
import { customIds } from './final-review-source.mjs';

declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

export async function controlEnclosingItem(ids: number[]) {
  let key = 0;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    key = ids[i];
    await read(chunk, key);
  }
}

export async function controlPropertyItem(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const filter = { key: 0 };
    filter.key = ids[i];
    await read(chunk, filter);
  }
}

export async function controlLogicalAlias(ids: number[], enabled: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const alias = enabled && chunk;
    if (alias) alias.splice(1);
    await read(chunk);
  }
}

export async function importedTagAlias(ids: number[]) {
  const tag = sql;
  const queryTag = tag;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(queryTag`SELECT * FROM UNNEST(${chunk}::int[])`);
  }
}

export async function controlShadowedTag(ids: number[], sql: (parts: TemplateStringsArray, ids: number[]) => unknown) {
  const tag = sql;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM UNNEST(${chunk}::int[])`);
  }
}

export async function controlCustomSlice() {
  const ids: number[] = customIds();
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk);
  }
}

type Ids = readonly number[];
type Input = Ids;

export async function arrayTypeAlias(ids: Input) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function controlShadowedTypeAlias() {
  type Ids = { length: number; slice(start: number, end: number): number[] };
  async function readAll(ids: Ids) {
    for (let i = 0; i < ids.length; i += CAP) {
      await read(ids.slice(i, i + CAP));
    }
  }
  return readAll(customIds());
}

export async function inlineTagAlias(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const tag = sql;
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM UNNEST(${chunk}::int[])`);
  }
}

export async function controlNestedPropertyItem(ids: number[], property: string) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    const filter: { keys: Record<string, number> } = { keys: {} };
    filter.keys[property] = ids[i];
    await read(chunk, filter);
  }
}

export async function shadowedPropertyItem(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const filter = { key: 0 };
    {
      const filter = { key: 0 };
      filter.key = ids[i];
      await read(ids.slice(i, i + CAP), filter);
    }
    await read(ids.slice(i, i + CAP), filter);
  }
}

export async function controlFactoryDefault(ids: Ids = customIds()) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function literalDefault(ids: Ids = [1, 2]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await read(ids.slice(i, i + CAP));
  }
}

export async function shadowedItemInitializer(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const filter = { key: 0 };
    const key = 0;
    {
      const filter = { key: ids[i] };
      await read(ids.slice(i, i + CAP), filter);
    }
    {
      const { key } = { key: ids[i] };
      await read(ids.slice(i, i + CAP), key);
    }
    await read(ids.slice(i, i + CAP), filter, key);
  }
}

export async function shadowedBatchEscape(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    {
      const chunk = ids.slice(i, i + CAP);
      await read(chunk);
    }
    await read(chunk);
  }
}

export async function varScalarReset(ids: number[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    {
      var key = ids[i];
    }
    var key: number;
    await read(ids.slice(i, i + CAP), key);
    var key = 0;
    await read(ids.slice(i, i + CAP), key);
  }
}

export async function controlConditionalVarReset(ids: number[], reset: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    var key = ids[i];
    if (reset) {
      var key = 0;
    }
    await read(ids.slice(i, i + CAP), key);
  }
}

export async function controlConditionalVarAssignment(ids: number[], reset: boolean) {
  var key: number;
  for (let i = 0; i < ids.length; i += CAP) {
    key = ids[i];
    if (reset) {
      var key: number;
      key = 0;
    }
    await read(ids.slice(i, i + CAP), key);
  }
}

export async function shadowedSwitchBatch(ids: number[], mode: string) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    switch (mode) {
      case 'single':
        const chunk = [ids[i]];
        await read(chunk);
        break;
    }
    await read(chunk);
  }
}

export async function controlSwitchAliasMutation(ids: number[], shrink: boolean) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    switch (shrink) {
      case true:
        const alias = chunk;
        alias.splice(1);
        break;
    }
    await read(chunk);
  }
}
