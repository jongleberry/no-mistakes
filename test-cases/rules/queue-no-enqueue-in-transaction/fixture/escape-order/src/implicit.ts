import { openBatch, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function later() {
  await using batch = await openBatch();
  await announce();
  inspectBatch(batch);
}

export async function earlier() {
  await using batch = await openBatch();
  inspectBatch(batch);
  await announce();
}

export async function repeated(tiles: number[]) {
  await using batch = await openBatch();
  for (const tile of tiles) {
    await announce(tile);
    inspectBatch(batch);
  }
}

export async function alternatives(ready: boolean) {
  await using batch = await openBatch();
  if (ready) {
    inspectBatch(batch);
  } else {
    await announce();
  }
  await announce();
}

export async function recovery() {
  await using batch = await openBatch();
  try {
    await announce();
    inspectBatch(batch);
  } catch {
    await announce();
  } finally {
    await announce();
  }
}

export async function cleanup() {
  await using batch = await openBatch();
  try {
    await announce();
  } catch {
    await announce();
  } finally {
    inspectBatch(batch);
  }
}

export async function synchronous() {
  await using batch = await openBatch();
  [1].forEach(() => announce());
  inspectBatch(batch);
}

export async function deferred() {
  await using batch = await openBatch();
  setTimeout(() => announce());
  inspectBatch(batch);
}
