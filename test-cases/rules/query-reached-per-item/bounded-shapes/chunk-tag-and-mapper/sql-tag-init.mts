import { SQL as sqlTag } from 'sql-template-strings';

declare function read(...args: unknown[]): Promise<void>;
const CAP = 100;

export async function afterInitAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

export async function afterInitChainedAlias(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chainedTag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

export const afterInitArrow = async (ids: string[]) => {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
};

export async function afterInitLocalAlias(ids: string[]) {
  const localTag = tag;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(localTag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function calledAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function calledBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
void calledBeforeInit(['a']);

async function transitivelyCalledBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
function invokeTransitive(ids: string[]) {
  return transitivelyCalledBeforeInit(ids);
}
void invokeTransitive(['a']);

void (async () => {
  const ids = ['a'];
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
})();

const topIds = ['a'];
for (let i = 0; i < topIds.length; i += CAP) {
  const chunk = topIds.slice(i, i + CAP);
  void read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
}

void hoistedCalledBeforeInit(['a']);
void hoistedDefaultBeforeInit(['a']);

async function destructuringDefaultBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
const [_startup = destructuringDefaultBeforeInit(['a'])] = [] as Promise<void>[];
void _startup;

export async function forwardChainedControl(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(badForwardTag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

export async function mutableTagControl(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(mutableTag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

const badForwardTag = laterTag;
const laterTag = sqlTag;
let mutableTag = sqlTag;
void (mutableTag = sqlTag);
const tag = sqlTag;
const chainedTag = tag;
void calledAfterInit(['a']);

async function hoistedCalledBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

export default async function hoistedDefaultBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
