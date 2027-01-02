import { randomUUID } from "node:crypto";
import * as idsNs from "./ids";
import defaultHandler, {
  exportedMakeKey,
  globalAlias,
  makeAlias,
  makeFnExpr,
  retryAlias,
} from "./reexports";
import { retry } from "./retry";
import { runTask } from "./wrapped-retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;
declare function sendRequest(input: unknown): Promise<void>;
declare function runWith(fn: () => string): void;
declare class CustomError extends Error {
  constructor(detail: string);
}

const { nextId: destructuredId } = idsNs;

function helperReturnsFresh() {
  return globalThis.crypto.randomUUID();
}

function sendWithKey(idempotencyKey: string) {
  return createItem({ idempotencyKey });
}

function escapeInHelper() {
  runWith(crypto.randomUUID);
}

function d6(idempotencyKey: string) {
  return createItem({ idempotencyKey });
}
function d5(k: string) {
  return d6(k);
}
function d4(k: string) {
  return d5(k);
}
function d3(k: string) {
  return d4(k);
}
function d2(k: string) {
  return d3(k);
}
function d1(k: string) {
  return d2(k);
}

export async function exerciseCallbacks(cond: boolean, spreadArgs: [() => Promise<void>]) {
  const stableKey = randomUUID();
  const localCb = () => createItem({ idempotencyKey: crypto.randomUUID() });

  await retry(defaultHandler);
  await retry(localCb);
  await retry(...spreadArgs);
  await retry(
    cond
      ? () => createItem({ idempotencyKey: crypto.randomUUID() })
      : () => createItem({ idempotencyKey: stableKey }),
  );
  await runTask("missing-prop", {} as { task: () => Promise<void> });
  await runTask("not-obj", "bad" as unknown as { task: () => Promise<void> });
  await retryAlias(() => createItem({ idempotencyKey: globalAlias() }));
  await retry(() => createItem({ idempotencyKey: makeFnExpr() }));
}

export async function exerciseExtendedFlows(
  cond: boolean,
  items: string[],
  dynHeader: string,
  draft: Record<string, unknown>,
  headers: Headers,
) {
  let lazyKey: string | undefined;
  let outerKey = "";
  let outerCond = "";
  const stableKey = randomUUID();

  await retry(async () => {
    const asCast = ((crypto["randomUUID"]() as string) satisfies string)!
      .toLowerCase();
    const viaTpl = `req-${String(helperReturnsFresh())}`;
    const viaConcat = "p-" + exportedMakeKey();
    const viaDestructured = destructuredId();
    const viaOptional = crypto?.randomUUID?.() ?? stableKey;
    const viaFreshNullish = crypto.randomUUID() ?? stableKey;
    const viaBothFresh = cond ? crypto.randomUUID() : destructuredId();
    const viaMixedCond = cond ? makeAlias() : stableKey;
    const viaAnd = cond && crypto.randomUUID();
    const arr = [crypto.randomUUID()];
    let localReassigned = crypto.randomUUID();
    localReassigned = "override";

    const viaHeaders = new Headers([
      ["Idempotency-Key", crypto.randomUUID()],
      [dynHeader, asCast],
    ]);
    headers.append(dynHeader, crypto.randomUUID());
    Object.assign({}, { idempotencyKey: crypto.randomUUID() });
    await sendWithKey(crypto.randomUUID());
    await escapeInHelper();
    await d1(crypto.randomUUID());

    outerKey = crypto.randomUUID();
    await createItem({ idempotencyKey: outerKey });
    if (cond) {
      outerCond = crypto.randomUUID();
    }
    await createItem({ idempotencyKey: outerCond });
    await createItem({ idempotencyKey: localReassigned });
    await createItem({ idempotencyKey: viaBothFresh });
    await createItem({ idempotencyKey: viaMixedCond });
    await createItem({ idempotencyKey: viaFreshNullish });

    if (!lazyKey) {
      lazyKey = crypto.randomUUID();
    } else if (cond) {
      lazyKey ||= crypto.randomUUID();
    } else {
      lazyKey ??= crypto.randomUUID();
    }

    (() => {
      void createItem({ idempotencyKey: crypto.randomUUID() });
    })();
    (function () {
      void createItem({ idempotencyKey: crypto.randomUUID() });
    })();

    try {
      await sendRequest(viaHeaders);
      void (0, createItem({ ...draft, idempotencyKey: viaTpl }));
      void arr;
    } catch (err) {
      for (let i = 0; i < 1; i++) {
        await createItem({ idempotencyKey: viaConcat });
      }
      for (const _k in draft) {
        await createItem({ idempotencyKey: viaDestructured });
      }
      for (const _item of items) {
        await createItem({ idempotencyKey: viaOptional });
      }
      let n = 0;
      while (n < 1) {
        n++;
        await createItem({ idempotencyKey: viaAnd });
      }
      do {
        throw new CustomError(crypto.randomUUID());
      } while (false);
    } finally {
      switch (items.length) {
        case 0:
          break;
        default:
          await Promise.resolve().then(
            cond
              ? () => createItem({ idempotencyKey: crypto.randomUUID() })
              : () => createItem({ idempotencyKey: stableKey }),
          );
      }
    }
  });
}
