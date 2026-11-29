import { beginTransaction, query } from "@example/db";
import { reserveJob } from "@example/locks";

export function parsedExtent(id: number) {
  let counter = 1;
  const divisor = 4;
  const of = 2;
  const half = of / 2;
  reserveJob(/* lock-reason: prevents: overlapping claims; writer: worker retry */ half);

  reserveJob(
    /* Pattern used to check the lock label. */ /[)]/,
    /* lock-reason: prevents: overlapping claims; writer: worker retry */
    id,
  );
  reserveJob(
    counter++ / (divisor / 2),
    /* lock-reason: prevents: overlapping claims; writer: worker retry */
    id,
  );
}

export async function localOrigins(id: number) {
  const sql = /* lock-reason: prevents: overlapping claims; writer: worker retry */ "SELECT id FROM jobs WHERE id = $1 FOR UPDATE"; await query(sql, [id]);
  // lock-reason: prevents: overlapping claims; writer: worker retry
  const helperSql = "SELECT acquire_lock($1)";
  await query(helperSql, [id]);

  other(/* lock-reason: prevents: overlapping claims; writer: worker retry */); await query("SELECT acquire_lock($1)", [id]);

  const tx = await beginTransaction();
  // lock-reason: prevents: overlapping claims; writer: worker retry
  await tx.query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [id]);
}
