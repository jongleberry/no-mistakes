import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

const noop = async () => {};

async function maybeFinalize(
  query: Awaited<ReturnType<typeof beginTransaction>>,
  shouldCommit: boolean,
) {
  if (shouldCommit) {
    await query.commit();
  }
}

export async function oneBranchFinalize(shouldCommit: boolean) {
  await using query = await beginTransaction();
  if (shouldCommit) {
    await finalize(query);
  }
  await send();
}

export async function tryWithoutCatchFinalize() {
  await using query = await beginTransaction();
  try {
    await query("SELECT 1");
    await finalize(query);
  } catch {
    // fell through without committing
  }
  await send();
}

export async function shortCircuitFinalize(shouldCommit: boolean) {
  await using query = await beginTransaction();
  shouldCommit && (await finalize(query));
  await send();
}

export async function ternaryFinalize(shouldCommit: boolean) {
  await using query = await beginTransaction();
  shouldCommit ? await finalize(query) : null;
  await send();
}

export async function awaitedTernaryFinalize(shouldCommit: boolean) {
  await using query = await beginTransaction();
  await (shouldCommit ? finalize(query) : noop());
  await send();
}

export async function optionalFinalize() {
  await using query = await beginTransaction();
  await finalize?.(query);
  await send();
}

export async function sameFilePartialFinalize(shouldCommit: boolean) {
  await using query = await beginTransaction();
  await maybeFinalize(query, shouldCommit);
  await send();
}

export async function tryOnlyFinalizeSwallowsCatch() {
  await using query = await beginTransaction();
  try {
    await finalize(query);
  } catch {
    // finalize may have rejected before committing
  }
  await send();
}

export async function tryOnlyFinalizeCatchExternalCall() {
  await using query = await beginTransaction();
  try {
    await finalize(query);
  } catch {
    await send();
  }
}

export async function finalizeCatchSwallowsRejection() {
  await using query = await beginTransaction();
  await finalize(query).catch(() => {});
  await send();
}

export async function finalizeThenTwoArgsSwallowsRejection() {
  await using query = await beginTransaction();
  await finalize(query).then(
    () => {},
    () => {},
  );
  await send();
}
