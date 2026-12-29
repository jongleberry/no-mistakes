import { openBatch, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function later() {
  const batch = await openBatch();
  await announce();
  inspectBatch(batch);
  await batch.commit();
}

export async function earlier() {
  const batch = await openBatch();
  inspectBatch(batch);
  await announce();
  await batch.commit();
}

export async function repeated(tiles: number[]) {
  const batch = await openBatch();
  for (const tile of tiles) {
    await announce(tile);
    inspectBatch(batch);
  }
  await batch.commit();
}

export async function alternatives(ready: boolean) {
  const batch = await openBatch();
  if (ready) {
    inspectBatch(batch);
  } else {
    await announce();
  }
  await announce();
  await batch.commit();
}

export async function recovery() {
  const batch = await openBatch();
  try {
    await announce();
    inspectBatch(batch);
  } catch {
    await announce();
  } finally {
    await announce();
  }
  await batch.commit();
}

export async function cleanup() {
  const batch = await openBatch();
  try {
    await announce();
  } catch {
    await announce();
  } finally {
    inspectBatch(batch);
  }
  await batch.commit();
}

export async function synchronous() {
  const batch = await openBatch();
  [1].forEach(() => announce());
  inspectBatch(batch);
  await batch.commit();
}

export async function deferred() {
  const batch = await openBatch();
  setTimeout(() => announce());
  inspectBatch(batch);
  await batch.commit();
}
