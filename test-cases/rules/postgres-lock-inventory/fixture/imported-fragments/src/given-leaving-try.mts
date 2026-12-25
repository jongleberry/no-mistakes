import { query } from "@example/db";
import { lockRows, orderById } from "./given-helpers.mts";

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
