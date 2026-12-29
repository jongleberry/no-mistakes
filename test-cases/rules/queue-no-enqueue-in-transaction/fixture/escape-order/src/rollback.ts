import { openBatch, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function later() {
  let batch = await openBatch();
  await announce();
  inspectBatch(batch);
  await batch.rollback();
}

export async function earlier() {
  let batch = await openBatch();
  inspectBatch(batch);
  await announce();
  await batch.rollback();
}

export async function repeated(tiles: number[]) {
  let batch = await openBatch();
  for (const tile of tiles) {
    await announce(tile);
    inspectBatch(batch);
  }
  await batch.rollback();
}

export async function alternatives(ready: boolean) {
  let batch = await openBatch();
  if (ready) {
    inspectBatch(batch);
  } else {
    await announce();
  }
  await announce();
  await batch.rollback();
}

export async function recovery() {
  let batch = await openBatch();
  try {
    await announce();
    inspectBatch(batch);
  } catch {
    await announce();
  } finally {
    await announce();
  }
  await batch.rollback();
}

export async function cleanup() {
  let batch = await openBatch();
  try {
    await announce();
  } catch {
    await announce();
  } finally {
    inspectBatch(batch);
  }
  await batch.rollback();
}

export async function synchronous() {
  let batch = await openBatch();
  [1].forEach(() => announce());
  inspectBatch(batch);
  await batch.rollback();
}

export async function deferred() {
  let batch = await openBatch();
  setTimeout(() => announce());
  inspectBatch(batch);
  await batch.rollback();
}
