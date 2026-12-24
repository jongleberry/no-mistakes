import { pool } from "./db";
import { parse, wrap } from "./notify";
import { withTransaction } from "./tx";

const SELECT = "SELECT 1";

export const inObject = (url: string) =>
  withTransaction(pool, async () => {
    return { pending: fetch(url) };
  });

export const expressionInObject = (url: string) =>
  withTransaction(pool, async () => ({ pending: fetch(url) }));

export const inArray = (url: string) =>
  withTransaction(pool, async () => {
    return [fetch(url)];
  });

export const expressionInArray = (url: string) => withTransaction(pool, async () => [fetch(url)]);

export const asArgument = (url: string) =>
  withTransaction(pool, async () => {
    return wrap(fetch(url));
  });

export const expressionAsArgument = (url: string) =>
  withTransaction(pool, async () => wrap(fetch(url)));

export const inCondition = (url: string) =>
  withTransaction(pool, async () => {
    return fetch(url) ? 1 : 0;
  });

export const firstCommaOperand = (url: string) =>
  withTransaction(pool, async () => (fetch(url), 1));

export const generatorCallback = (url: string) =>
  withTransaction(pool, async function* () {
    return fetch(url);
  });

export const uncalledArrow = (url: string) =>
  withTransaction(pool, async () => {
    const later = () => fetch(url);
    return 1;
  });

export const uncalledFunction = (url: string) =>
  withTransaction(pool, async () => {
    function later() {
      return fetch(url).then(parse);
    }
    return 1;
  });

export const shadowedPromise = (url: string, joiner: PromiseConstructor) =>
  withTransaction(pool, async () => {
    const Promise = joiner;
    return Promise.all([fetch(url)]);
  });

export const unusedSavedChain = (url: string) =>
  withTransaction(pool, async (tx) => {
    const pending = fetch(url).then(parse);
    await tx.query(SELECT);
  });

export const transactionClient = () =>
  withTransaction(pool, async (tx) => {
    return tx.query(SELECT);
  });

export const expressionTransactionClient = () =>
  withTransaction(pool, async (tx) => tx.query(SELECT).then(parse));

export const notInTransaction = (url: string) => fetch(url);
