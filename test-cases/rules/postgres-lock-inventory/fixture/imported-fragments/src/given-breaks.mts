import { query } from "@example/db";
import { lockRows, orderById } from "./given-helpers.mts";

type Soft = (error: unknown) => boolean;

export async function switchBreakInCatch(id: string, kind: string, run: () => void, soft: Soft) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        lockRows(s);
        if (soft(e)) break;
        throw e;
      }
      await query(s); // CLEAN
      break;
  }
  await query(s); // LOCK
}

export async function labelBreakInCatch(id: string, run: () => void, soft: Soft) {
  const s = orderById(id);
  work: {
    try {
      run();
    } catch (e) {
      lockRows(s);
      if (soft(e)) break work;
      throw e;
    }
    await query(s); // CLEAN
  }
  await query(s); // LOCK
}

export async function breakBeforeLock(id: string, kind: string, run: () => void, soft: Soft) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        if (soft(e)) break;
        lockRows(s);
        throw e;
      }
  }
  await query(s); // CLEAN
}

export async function noBreak(id: string, kind: string, run: () => void) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        lockRows(s);
        throw e;
      }
  }
  await query(s); // CLEAN
}

export async function ifWithoutTry(id: string, kind: string, x: boolean, y: boolean) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      if (x) {
        lockRows(s);
        if (y) break;
        throw new Error("stop");
      }
      await query(s); // CLEAN
  }
  await query(s); // LOCK
}

export async function labelIfWithoutTry(id: string, x: boolean, y: boolean) {
  const s = orderById(id);
  work: {
    if (x) {
      lockRows(s);
      if (y) break work;
      throw new Error("stop");
    }
    await query(s); // CLEAN
  }
  await query(s); // LOCK
}

export async function innerLoopBreak(ids: string[], id: string, kind: string, run: () => void) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        lockRows(s);
        for (const other of ids) if (other === id) break;
        throw e;
      }
  }
  await query(s); // CLEAN
}

export async function innerSwitchBreak(id: string, kind: string, run: () => void) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        lockRows(s);
        switch (id) {
          case "x":
            break;
        }
        throw e;
      }
  }
  await query(s); // CLEAN
}

export async function breakIsLastButOne(id: string, kind: string, run: () => void, soft: Soft) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      try {
        run();
      } catch (e) {
        if (soft(e)) {
          lockRows(s);
          break;
        }
        return;
      }
  }
  await query(s); // LOCK
}

export async function lockedCase(id: string, kind: string, x: boolean) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      lockRows(s);
      if (x) break;
      throw new Error("stop");
  }
  await query(s); // LOCK
}

export async function queryAfterReturnArrow(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return () => 1;
    }
    open();
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterReturnFunction(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return function () { return 1; };
    }
    open();
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterReturnMethod(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return { run() { return 1; } };
    }
    open();
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterReturnPlus(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return +1;
    }
    open();
  } catch {}
  await query(s); // CLEAN
}

export async function queryAfterReturnPlusBigInt(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return +1n;
    }
    open();
  } catch {}
  await query(s); // LOCK
}

export async function queryAfterReturnCall(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return open();
    }
    open();
  } catch {}
  await query(s); // LOCK
}

export async function queryAfterReturnComputedMethod(id: string, x: boolean, open: () => string) {
  const s = orderById(id);
  try {
    if (x) {
      lockRows(s);
      return { [open()]() { return 1; } };
    }
    open();
  } catch {}
  await query(s); // LOCK
}

export async function breakInDeadBranch(id: string) {
  const s = orderById(id);
  const strict = false;
  work: {
    if (strict) {
      lockRows(s);
      break work;
    }
  }
  await query(s); // CLEAN
}

export async function breakInDeadCase(id: string, kind: string) {
  const s = orderById(id);
  switch (kind) {
    case "a":
      if (false) {
        lockRows(s);
        break;
      }
  }
  await query(s); // CLEAN
}

export async function breakInLiveBranch(id: string, kind: string) {
  const s = orderById(id);
  const strict = true;
  work: {
    if (strict) {
      lockRows(s);
      break work;
    }
    throw new Error(kind);
  }
  await query(s); // LOCK
}
