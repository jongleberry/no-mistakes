import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

declare const unknownObj: Record<string, unknown>;

export async function run(rows: string[]) {
  await runBatch(
    rows,
    await {
      then(resolve: (cb: Callback) => void) {
        resolve((id) => write(id));
      },
    },
  );
  await runBatch(
    rows,
    await {
      then: (resolve: (cb: Callback) => void) => resolve((id) => write(id)),
    },
  );
  await runBatch(
    rows,
    (await {
      then(resolve: (cb: undefined) => void) {
        resolve(undefined);
      },
    }) ?? write,
  );
  await runBatch(
    rows,
    await {
      get then() {
        return (resolve: (cb: Callback) => void) => resolve(write);
      },
    },
  );
  await runBatch(rows, await ({ ...unknownObj } as unknown as Promise<Callback>));

  const localThenable = {
    then(resolve: (cb: Callback) => void) {
      resolve(write);
    },
  };
  await runBatch(rows, await localThenable);

  const patchedObj = { ok: true };
  Object.assign(patchedObj, {
    then(resolve: (cb: Callback) => void) {
      resolve(write);
    },
  });
  await runBatch(rows, await (patchedObj as unknown as Promise<Callback>));

  const mutatedObj: { ok: boolean; then?: unknown } = { ok: true };
  mutatedObj.then = (resolve: (cb: Callback) => void) => resolve(write);
  await runBatch(rows, await (mutatedObj as unknown as Promise<Callback>));

  await runBatch(rows, (await (async () => {})) ?? write);
  await runBatch(rows, (await (function () {})) ?? write);
  await runBatch(rows, await ((id: string) => write(id)));
  await runBatch(rows, ((await { ok: true }) as unknown as Callback) ?? write);
  await runBatch(rows, (await { ok: true }) as unknown as Callback);

  const freshObj = { ok: true };
  await runBatch(rows, ((await freshObj) as unknown as Callback) ?? write);
  await runBatch(rows, ((await { then: undefined }) as unknown as Callback) ?? write);
  await runBatch(rows, ((await []) as unknown as Callback) ?? write);
}
