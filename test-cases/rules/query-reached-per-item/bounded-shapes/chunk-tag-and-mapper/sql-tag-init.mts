import { SQL as sqlTag } from 'sql-template-strings';

declare function read(...args: unknown[]): Promise<void>;
declare function countItems(): number;
declare function register(handlers: unknown): void;
declare class BaseHandler {}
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

export type HandlerMap = typeof handlers;
const handlers = {
  process: storedAfterInit,
  run(ids: string[]) {
    return storedAfterInit(ids);
  },
  list: [storedAfterInit],
  fallback: true ? storedAfterInit : afterInitAlias,
  orRef: afterInitAlias || storedAfterInit,
  label: `ok`,
} as const;
const mixedHandlers = { count: countItems(), process: mixedAfterInit };
export class DeferredHandler extends BaseHandler {
  process = classAfterInit;
  static ref = classAfterInit;
  run(ids: string[]) {
    return classAfterInit(ids);
  }
}
const _passiveClassExpr = class {
  run(ids: string[]) {
    return storedAfterInit(ids);
  }
};
const _passiveSeq = (0, storedAfterInit);
void _passiveClassExpr;
void _passiveSeq;
let deferredRef: typeof reassignedAfterInit | undefined;
deferredRef = reassignedAfterInit;

const eagerHandlers = { process: calledViaObjectBeforeInit };
void eagerHandlers.process(['a']);
const _eagerSpread = { ...eagerHandlers };
const _eagerArraySpread = [...[calledViaObjectBeforeInit]];
void _eagerSpread;
void _eagerArraySpread;
register({ process: registeredBeforeInit });
class EagerStatic {
  static init = staticBeforeInit(['a']);
  static {
    void staticBeforeInit(['a']);
  }
}
void EagerStatic;
class EagerInstance {
  run(ids: string[]) {
    return calledViaObjectBeforeInit(ids);
  }
}
void new EagerInstance().run(['a']);
let eagerRef: typeof reassignedBeforeInit | undefined;
eagerRef = reassignedBeforeInit;
void eagerRef(['a']);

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
const _passiveMulti = storedAfterInit,
  multiTag = sqlTag,
  _afterMulti = multiDeclAfterInit(['a']);
void _passiveMulti;
void _afterMulti;
void calledAfterInit(['a']);
void handlers.process(['a']);
void mixedHandlers.process(['a']);
void new DeferredHandler().run(['a']);
void deferredRef(['a']);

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

async function storedAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function mixedAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function classAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function reassignedAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function multiDeclAfterInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(multiTag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function calledViaObjectBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function registeredBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function staticBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}

async function reassignedBeforeInit(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(tag`SELECT * FROM items WHERE id = ANY(${chunk})`);
  }
}
