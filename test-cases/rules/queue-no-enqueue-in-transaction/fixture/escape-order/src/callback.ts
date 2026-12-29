import { atomic, inspectBatch } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function later() {
  await atomic(async (batch) => {
    await announce();
    inspectBatch(batch);
  });
}

export async function earlier() {
  await atomic(async (batch) => {
    inspectBatch(batch);
    await announce();
  });
}

export async function repeated(tiles: number[]) {
  await atomic(async (batch) => {
    for (const tile of tiles) {
      await announce(tile);
      inspectBatch(batch);
    }
  });
}

export async function alternatives(ready: boolean) {
  await atomic(async (batch) => {
    if (ready) {
      inspectBatch(batch);
    } else {
      await announce();
    }
    await announce();
  });
}

export async function recovery() {
  await atomic(async (batch) => {
    try {
      await announce();
      inspectBatch(batch);
    } catch {
      await announce();
    } finally {
      await announce();
    }
  });
}

export async function cleanup() {
  await atomic(async (batch) => {
    try {
      await announce();
    } catch {
      await announce();
    } finally {
      inspectBatch(batch);
    }
  });
}

export async function synchronous() {
  await atomic(async (batch) => {
    [1].forEach(() => announce());
    inspectBatch(batch);
  });
}

export async function deferred() {
  await atomic(async (batch) => {
    setTimeout(() => announce());
    inspectBatch(batch);
  });
}
