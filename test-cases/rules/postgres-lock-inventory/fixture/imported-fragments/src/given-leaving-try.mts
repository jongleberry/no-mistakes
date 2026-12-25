import { query } from "@example/db";
import { log as report } from "@example/log";
import { addLimit, lockedById, lockRows, orderById } from "./given-helpers.mts";

export async function throwThenCatch(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      throw new Error("stop");
    }
  } catch {
    await query(s); // LOCK
  }
}

export async function elseThrowThenCatch(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      console.log(s);
    } else {
      lockRows(s);
      throw new Error("stop");
    }
  } catch {
    await query(s); // LOCK
  }
}

export async function returnThenFinally(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return;
    }
  } finally {
    await query(s); // LOCK
  }
}

export async function continueThenFinally(ids: string[], x: boolean) {
  for (const id of ids) {
    const s = orderById(id);
    try {
      if (x) {
        lockRows(s);
        continue;
      }
    } finally {
      await query(s); // LOCK
    }
  }
}

export async function switchReturnThenFinally(id: string, kind: string) {
  const s = orderById(id);
  try {
    switch (kind) {
      case "locked":
        lockRows(s);
        return;
      default:
        break;
    }
  } finally {
    await query(s); // LOCK
  }
}

export async function switchThrowThenCatch(id: string, kind: string) {
  const s = orderById(id);
  try {
    switch (kind) {
      case "locked":
        lockRows(s);
        throw new Error("stop");
      default:
        break;
    }
  } catch {
    await query(s); // LOCK
  }
}

export async function catchReturnThenFinally(id: string, x: boolean, mayThrow: () => void) {
  const s = orderById(id);
  try {
    mayThrow();
  } catch {
    if (x) {
      lockRows(s);
      return;
    }
  } finally {
    await query(s); // LOCK
  }
}

export async function throwOnly(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) throw new Error("stop");
  } catch {
    await query(s); // CLEAN
  }
}

export async function readThenThrow(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      console.log(s);
      throw new Error("stop");
    }
  } catch {
    await query(s); // CLEAN
  }
}

export async function readOnlyInTry(id: string) {
  const s = orderById(id);
  try {
    console.log(s);
  } catch {
    await query(s); // CLEAN
  }
}

export async function queryAfterLeavingIfInTry(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      throw new Error("stop");
    }
    await query(s); // CLEAN
  } catch {}
}

export async function returnOutsideTry(id: string, x: boolean) {
  const s = orderById(id);
  if (x) {
    lockRows(s);
    return;
  }
  await query(s); // CLEAN
}

export async function queryAfterReturnFinally(id: string, x: boolean, release: () => void) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return await query(s); // LOCK
    }
  } finally {
    release();
  }
  return await query(s); // CLEAN
}

export async function queryAfterThrowFinally(id: string, x: boolean, release: () => void) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      throw new Error("stop");
    }
  } finally {
    release();
  }
  return await query(s); // CLEAN
}

export async function queryAfterContinueFinally(ids: string[], x: boolean, release: () => void) {
  for (const id of ids) {
    const s = orderById(id);
    try {
      if (x) {
        lockRows(s);
        continue;
      }
    } finally {
      release();
    }
    await query(s); // CLEAN
  }
}

export async function queryAfterSwitchReturnFinally(
  id: string,
  kind: string,
  release: () => void,
) {
  const s = orderById(id);
  try {
    switch (kind) {
      case "locked":
        lockRows(s);
        return;
      default:
        break;
    }
  } finally {
    release();
  }
  await query(s); // CLEAN
}

export async function queryAfterCatchReturnFinally(
  id: string,
  x: boolean,
  mayThrow: () => void,
  release: () => void,
) {
  const s = orderById(id);
  try {
    mayThrow();
  } catch {
    if (x) {
      lockRows(s);
      return;
    }
  } finally {
    release();
  }
  await query(s); // CLEAN
}

export async function queryAfterCatchRethrow(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return;
    }
  } catch (err) {
    throw err;
  }
  await query(s); // CLEAN
}

export async function queryAfterCatchReturn(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return;
    }
  } catch {
    return;
  }
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthrough(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return;
    }
  } catch {}
  await query(s); // CLEAN
}

export async function lockedCountNotDoubled(id: string, x: boolean, release: () => void) {
  const s = lockedById(id);
  try {
    if (x) {
      addLimit(s, 1);
      return;
    }
  } finally {
    release();
  }
  await query(s); // LOCK
}

export async function opaqueCallInLeavingArm(id: string, x: boolean, release: () => void) {
  const s = orderById(id);
  try {
    if (x) {
      report(s);
      return;
    }
  } finally {
    release();
  }
  await query(s); // CLEAN
}

export async function finallyMutationKeptAfterTry(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return;
    }
  } finally {
    lockRows(s);
  }
  await query(s); // LOCK
}

export async function nestedTryLeaving(id: string, x: boolean, release: () => void) {
  const s = orderById(id);
  try {
    try {
      if (x) {
        lockRows(s);
        return;
      }
    } finally {
      release();
    }
    await query(s); // CLEAN
  } finally {
    await query(s); // LOCK
  }
}

export async function catchRethrowIntoOuterCatch(id: string, work: () => Promise<void>) {
  const s = orderById(id);
  try {
    try {
      await work();
    } catch (e) {
      lockRows(s);
      throw e;
    }
  } catch {
    await query(s); // LOCK
  }
}

export async function catchRethrowIntoOuterFinally(id: string, work: () => Promise<void>) {
  const s = orderById(id);
  try {
    try {
      await work();
    } catch (e) {
      lockRows(s);
      throw e;
    }
  } finally {
    await query(s); // LOCK
  }
}

export async function catchRethrowWithFinallyIntoOuterCatch(
  id: string,
  work: () => Promise<void>,
  release: () => void,
) {
  const s = orderById(id);
  try {
    try {
      await work();
    } catch (e) {
      lockRows(s);
      throw e;
    } finally {
      release();
    }
  } catch {
    await query(s); // LOCK
  }
}

export async function catchBreakInLoop(
  id: string,
  items: string[],
  work: (item: string) => Promise<void>,
) {
  const s = orderById(id);
  for (const item of items) {
    try {
      await work(item);
    } catch {
      lockRows(s);
      break;
    }
  }
  await query(s); // GAP
}

export async function catchBreakReassignedInLoop(
  fallback: string,
  ids: string[],
  work: (id: string) => Promise<void>,
) {
  let s = orderById(fallback);
  for (const id of ids) {
    s = orderById(id);
    try {
      await work(id);
    } catch {
      lockRows(s);
      break;
    }
  }
  await query(s); // GAP
}

export async function catchBreakWithFinallyInLoop(
  id: string,
  items: string[],
  work: (item: string) => Promise<void>,
  release: () => void,
) {
  const s = orderById(id);
  for (const item of items) {
    try {
      await work(item);
    } catch {
      lockRows(s);
      break;
    } finally {
      release();
    }
  }
  await query(s); // GAP
}

export async function catchContinueInLoop(
  id: string,
  items: string[],
  work: (item: string) => Promise<void>,
) {
  const s = orderById(id);
  for (const item of items) {
    try {
      await work(item);
    } catch {
      lockRows(s);
      continue;
    }
  }
  await query(s); // GAP
}

export async function catchReturnInCallback(
  id: string,
  items: string[],
  work: (item: string) => void,
) {
  const s = orderById(id);
  items.forEach((item) => {
    try {
      work(item);
    } catch {
      lockRows(s);
      return;
    }
  });
  await query(s); // GAP
}

export async function catchBreakInSwitchInsideLoop(
  ids: string[],
  kind: string,
  work: (id: string) => Promise<void>,
) {
  for (const id of ids) {
    const s = orderById(id);
    switch (kind) {
      case "a":
        try {
          await work(id);
        } catch {
          lockRows(s);
          break;
        }
        break;
    }
    await query(s); // LOCK
  }
}

export async function queryAfterCatchFallthroughThrow(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      throw new Error("stop");
    }
  } catch {}
  await query(s); // LOCK
}

export async function queryAfterCatchFallthroughReturnExpr(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return await query(s); // LOCK
    }
  } catch {}
  await query(s); // LOCK
}

export async function queryAfterCatchFallthroughContinue(ids: string[], x: boolean) {
  for (const id of ids) {
    const s = orderById(id);
    try {
      if (x) {
        lockRows(s);
        continue;
      }
    } catch {}
    await query(s); // CLEAN
  }
}

export async function nestedTryReturnIntoOuterCatchFallthrough(
  id: string,
  x: boolean,
  release: () => void,
) {
  const s = orderById(id);
  try {
    try {
      if (x) {
        lockRows(s);
        return;
      }
    } finally {
      release();
    }
  } catch {}
  await query(s); // CLEAN
}

export async function nestedTryThrowIntoOuterCatchFallthrough(
  id: string,
  x: boolean,
  release: () => void,
) {
  const s = orderById(id);
  try {
    try {
      if (x) {
        lockRows(s);
        throw new Error("stop");
      }
    } finally {
      release();
    }
  } catch {}
  await query(s); // LOCK
}

export async function labeledContinueInIf(ids: string[], xs: boolean[]) {
  outer: for (const id of ids) {
    for (const x of xs) {
      const s = orderById(id);
      if (x) {
        lockRows(s);
        continue outer;
      }
      await query(s); // CLEAN
    }
  }
}

export async function labeledContinueInSwitch(ids: string[], kind: string) {
  outer: for (const id of ids) {
    const s = orderById(id);
    switch (kind) {
      case "a":
        lockRows(s);
        continue outer;
      case "b":
        await query(s); // CLEAN
        break;
    }
  }
}

export async function queryAfterCatchFallthroughAwaitBeforeReturn(
  id: string,
  x: boolean,
  audit: () => Promise<void>,
) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      await audit();
      return;
    }
  } catch {}
  await query(s); // LOCK
}

export async function queryAfterCatchFallthroughAwaitBeforeContinue(
  ids: string[],
  x: boolean,
  audit: () => Promise<void>,
) {
  for (const id of ids) {
    const s = orderById(id);
    try {
      if (x) {
        lockRows(s);
        await audit();
        continue;
      }
    } catch {}
    await query(s); // LOCK
  }
}

export async function queryAfterCatchFallthroughAwaitBeforeLock(
  id: string,
  x: boolean,
  audit: () => Promise<void>,
) {
  const s = orderById(id);
  try {
    if (x) {
      await audit();
      lockRows(s);
      return;
    }
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthroughReturnArray(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return [];
    }
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthroughReturnObject(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return { ok: true };
    }
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthroughReturnNegLiteral(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return -1;
    }
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthroughReturnTemplate(id: string, x: boolean) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return `done`;
    }
  } catch {}
  await query(s); // CLEAN
}

export async function nestedTryInnerCatchIntoOuterCatch(id: string, x: boolean) {
  const s = orderById(id);
  try {
    try {
      if (x) {
        lockRows(s);
        throw new Error("stop");
      }
    } catch {
      return;
    }
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterCatchFallthroughNestedSafeBeforeReturn(
  id: string,
  x: boolean,
  audit: () => Promise<void>,
) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      const later = () => audit();
      function deferred() {
        return audit();
      }
      try {
        await audit();
      } catch {
      } finally {
        void later;
        void deferred;
      }
      return;
    }
  } catch {}
  await query(s); // CLEAN
}
