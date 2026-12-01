import { beginTransaction } from "@example/db";

export async function literalWins(defaults: Record<string, unknown>) {
  const tx = await beginTransaction({ ...defaults, isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(1)");
  await tx.commit();

  await beginTransaction(async (tx) => {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(2)");
  }, { ...defaults, isolationLevel: "serializable" });
}

export async function spreadWins(defaults: Record<string, unknown>) {
  const tx = await beginTransaction({ isolationLevel: "serializable", ...defaults });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(3)");
  await tx.commit();
}

export async function conditionalCatch(preflight: () => Promise<void>) {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  try {
    await preflight();
  } catch {
    await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");
  }
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(4)");
  await tx.commit();
}

export async function computedOptionKey(key: string) {
  const known = await beginTransaction({ ["isolationLevel"]: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await known.query("SELECT pg_advisory_xact_lock(5)");
  await known.commit();

  const uncertain = await beginTransaction({ isolationLevel: "serializable", [key]: "read committed" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await uncertain.query("SELECT pg_advisory_xact_lock(6)");
  await uncertain.commit();
}

export async function recoverableTry(preflight: () => Promise<void>) {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  try {
    await preflight();
    await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");
  } catch {}
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(7)");
  await tx.commit();
}

export async function conditionalThenCertain(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "serializable", label: "writer" });
  if (flag) {
    await tx.query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED");
  }
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(8)");
  await tx.commit();
}

export async function getterIsolation() {
  const tx = await beginTransaction({ get isolationLevel() { return "serializable"; } });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(9)");
  await tx.commit();
}

export async function unrecognizedIsolation() {
  const tx = await beginTransaction({ isolationLevel: "snapshot" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(10)");
  await tx.commit();
}

export async function completedNestedBranch(outer: boolean, early: boolean) {
  if (outer) {
    const run = async () => {
      const tx = await beginTransaction({ isolationLevel: "read committed" });
      if (early) {
        await tx.commit();
        return;
      }
      await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
      // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
      await tx.query("SELECT pg_advisory_xact_lock(11)");
      await tx.commit();
    };
    await run();
  }
}

export async function differingIsolationAlternatives(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(flag
    ? "SET TRANSACTION ISOLATION LEVEL READ COMMITTED"
    : "SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(12)");
  await tx.commit();
}

export async function settingOrOption(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(flag
    ? "SET TRANSACTION ISOLATION LEVEL READ COMMITTED"
    : "SET LOCAL statement_timeout = '1s'");
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(13)");
  await tx.commit();
}

export async function setWithinCaughtTry() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  try {
    await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(14)");
  } catch {
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(15)");
  }
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(16)");
  await tx.commit();
}

export async function conditionalSetWithinCaughtTry(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  try {
    if (flag) {
      await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
    }
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(17)");
  } catch {}
}

export async function setWithinCatch(preflight: () => Promise<void>) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  try {
    await preflight();
  } catch {
    await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
    // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
    await tx.query("SELECT pg_advisory_xact_lock(18)");
  }
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(19)");
  await tx.commit();
}

export async function differingBeginAlternatives(flag: boolean) {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query(flag
    ? "BEGIN ISOLATION LEVEL READ COMMITTED"
    : "BEGIN ISOLATION LEVEL SERIALIZABLE");
  await tx.query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE");
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await tx.query("SELECT pg_advisory_xact_lock(20)");
  await tx.commit();
}
