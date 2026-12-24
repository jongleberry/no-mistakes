import { pool } from "./db";
import { notify, parse } from "./notify";
import { withTransaction } from "./tx";

const SELECT = "SELECT 1";

export const returned = (url: string) =>
  withTransaction(pool, async () => {
    return fetch(url);
  });

export const expressionBody = (url: string) => withTransaction(pool, async () => fetch(url));

export const returnedHelper = (url: string) =>
  withTransaction(pool, async () => {
    return notify(url);
  });

export const expressionHelper = (url: string) => withTransaction(pool, async () => notify(url));

export const mapped = (urls: string[]) =>
  withTransaction(pool, async () => {
    return Promise.all(urls.map(notify));
  });

export const expressionMapped = (urls: string[]) =>
  withTransaction(pool, async () => Promise.all(urls.map(notify)));

export const chained = (url: string) =>
  withTransaction(pool, async () => {
    return fetch(url).then(parse);
  });

export const expressionChained = (url: string) =>
  withTransaction(pool, async () => fetch(url).catch(() => null).finally(() => undefined));

export const awaitedChain = (url: string) =>
  withTransaction(pool, async () => {
    await fetch(url).then(parse);
  });

export const conditional = (url: string, wanted: boolean) =>
  withTransaction(pool, async () => {
    return wanted ? fetch(url) : null;
  });

export const conditionalAlternate = (url: string, skip: boolean) =>
  withTransaction(pool, async () => (skip ? null : fetch(url)));

export const andOperand = (url: string, wanted: boolean) =>
  withTransaction(pool, async () => {
    return wanted && fetch(url);
  });

export const orOperand = (url: string, cached: Response | null) =>
  withTransaction(pool, async () => cached || fetch(url));

export const nullishOperand = (url: string, cached: Response | null) =>
  withTransaction(pool, async () => {
    return cached ?? fetch(url);
  });

export const lastCommaOperand = (url: string) =>
  withTransaction(pool, async () => {
    return SELECT, fetch(url);
  });

export const all = (url: string) =>
  withTransaction(pool, async () => {
    return Promise.all([fetch(url)]);
  });

export const allSettled = (url: string) =>
  withTransaction(pool, async () => Promise.allSettled([fetch(url)]));

export const any = (url: string) =>
  withTransaction(pool, async () => {
    return Promise.any([fetch(url)]);
  });

export const race = (url: string) =>
  withTransaction(pool, async () => Promise.race([fetch(url).then(parse)]));

export const savedChain = (url: string) =>
  withTransaction(pool, async (tx) => {
    const pending = fetch(url).then(parse);
    await tx.query(SELECT);
    await pending;
  });

export const returnedAwait = (url: string) =>
  withTransaction(pool, async () => {
    return await fetch(url);
  });

export const returnedIdentifier = (url: string) =>
  withTransaction(pool, async () => {
    const pending = fetch(url);
    return pending;
  });

export const returnedPoolQuery = () =>
  withTransaction(pool, async () => {
    return pool.query(SELECT);
  });
