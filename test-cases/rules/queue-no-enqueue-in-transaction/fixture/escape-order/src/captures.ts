import { openBatch, inspectBatch, schedule } from "@kiln/store";
import { announce } from "@kiln/feed";

export async function before() {
  await using batch = await openBatch();
  const inspect = () => inspectBatch(batch);
  await inspect();
  await announce();
}

export async function after() {
  await using batch = await openBatch();
  await announce();
  const inspect = async function () {
    await inspectBatch(batch);
  };
  await inspect();
  await announce();
}

export async function unknown() {
  await using batch = await openBatch();
  await announce();
  schedule(() => batch.inspect());
  await announce();
}

export async function hoisted() {
  await using batch = await openBatch();
  await inspect();
  await announce();
  function inspect() {
    return inspectBatch(batch);
  }
}

export async function repeated(ids: number[]) {
  await using batch = await openBatch();
  await announce();
  for (const id of ids) {
    await announce(id);
    schedule(() => inspectBatch(batch, id));
  }
  await announce();
}

export async function awaited() {
  await using batch = await openBatch();
  await announce();
  await (async () => batch.rollback())();
  await announce();
}

export async function synchronous() {
  await using batch = await openBatch();
  [1].forEach(() => batch.inspect());
  await announce();
}

export async function hoistedAfterClose() {
  const batch = await openBatch();
  await inspect();
  await announce();
  await batch.commit();
  function inspect() {
    return inspectBatch(batch);
  }
}

export async function captureAfterCommit(first: boolean) {
  const batch = await openBatch();
  await announce();
  await batch.commit();
  if (first) {
    schedule(() => batch.inspect());
  } else {
    await announce();
  }
  await announce();
}

export async function nestedCaptureAfterCommit(first: boolean, second: boolean) {
  const batch = await openBatch();
  await batch.commit();
  if (first) {
    await announce();
  } else if (second) {
    await announce();
  } else {
    schedule(() => inspectBatch(batch));
  }
  await announce();
}

export async function nestedThenAfterCommit(first: boolean, second: boolean) {
  const batch = await openBatch();
  await batch.commit();
  if (first) {
    if (second) {
      schedule(() => inspectBatch(batch));
    } else {
      await announce();
    }
  } else {
    await announce();
  }
  await announce();
}
