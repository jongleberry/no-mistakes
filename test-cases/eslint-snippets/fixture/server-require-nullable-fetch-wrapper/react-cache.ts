import ReactDefault, { cache, cache as memoize, memo as fakeCache } from "react";
import * as ReactNs from "react";
import { cache as otherCache } from "./other-cache";

type Item = { id: string };
type MaybeItem = Item | null;
type Loader = () => Promise<Item | null>;

declare const api: { get(path: string): Promise<Item | null> };
declare const dynamicModule: string;
declare function nullableEntity<T>(value: T): T | null;

const { cache: cjsCache } = require("react");
const cachedAlias = cache;

function localCache<T>(fn: T): T {
  return fn;
}

// Reported: exported nullable loaders wrapped in React's cache.
export const loadDirect = cache(async (): Promise<Item | null> => api.get("/item/1"));
export const loadAliased = memoize(async (): Promise<Item | null> => api.get("/item/2"));
export const loadNamespace = ReactNs.cache(async (): Promise<Item | null> => api.get("/item/3"));
export const loadDefaultImport = ReactDefault.cache(
  async (): Promise<Item | null> => api.get("/item/4"),
);
export const loadCjs = cjsCache(async (): Promise<Item | null> => api.get("/item/5"));
export const loadConstAlias = cachedAlias(async (): Promise<Item | null> => api.get("/item/6"));
export const loadFnExpr = cache(async function (): Promise<Item | null> {
  return api.get("/item/7");
});
export const loadWrappedInner = cache(
  (async (): Promise<Item | null> => api.get("/item/8")) satisfies Loader,
);
export const loadWrappedOuter = cache(
  async (): Promise<Item | null> => api.get("/item/9"),
) as Loader;
export const loadWrappedCallee = (cache as typeof cache)(
  async (): Promise<Item | null> => api.get("/item/10"),
);
export const loadCallForward = cache.call(
  undefined,
  async (): Promise<Item | null> => api.get("/item/11"),
);
export const loadApplyForward = cache.apply(undefined, [
  async (): Promise<Item | null> => api.get("/item/12"),
]);
export const loadNestedCache = cache(cache(async (): Promise<Item | null> => api.get("/item/13")));
const loadExportedLater = cache(async (): Promise<Item | null> => api.get("/item/14"));
export { loadExportedLater };
export default cache(async (): Promise<Item | null> => api.get("/item/15"));
export const loadHinted = cache(async (): Promise<MaybeItem> => api.get("/item/16"));
export const loadVarTyped: Loader = cache(async () => api.get("/item/17"));

// Clean twins: wrapped fetch, non-nullable, unannotated, non-exported, or non-react cache.
export const okWrapped = cache(
  async (): Promise<Item | null> => nullableEntity(api.get("/item/ok-1")),
);
export const okNonNullable = cache(async (): Promise<Item> => api.get("/item/ok-2") as Promise<Item>);
export const okUnannotated = cache(async () => api.get("/item/ok-3"));
const internalLoad = cache(async (): Promise<Item | null> => api.get("/item/ok-4"));
export const okOtherModule = otherCache(async (): Promise<Item | null> => api.get("/item/ok-5"));
export const okOtherExport = fakeCache(async (): Promise<Item | null> => api.get("/item/ok-6"));
export const okLocalCache = localCache(async (): Promise<Item | null> => api.get("/item/ok-7"));
export const okDynamicRequire = require(dynamicModule).cache(
  async (): Promise<Item | null> => api.get("/item/ok-8"),
);
export const okThisArgOnly = cache.call(async (): Promise<Item | null> => api.get("/item/ok-9"));
void internalLoad;
