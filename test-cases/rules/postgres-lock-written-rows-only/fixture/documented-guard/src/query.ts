import { query } from "@example/db";

// lock-reason: prevents: lock inversion; writer: competing worker
export async function functionCommentDoesNotCover(id: string) {
  await query(
    "UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)",
    [id],
  );
}

export async function documentedTs(id: string) {
  // lock-reason: prevents: lock inversion; writer: competing worker
  await query(
    "UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)",
    [id],
  );
}

export async function documentedSql(id: string) {
  await query(
    `UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id
     -- lock-reason: prevents: lock inversion; writer: competing worker
     FOR UPDATE)`,
    [id],
  );
}

// lock-reason: prevents: lock inversion
export async function missingWriter(id: string) {
  await query(
    "UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)",
    [id],
  );
}

// lock-reason: prevents: lock inversion; writer: competing worker
const unrelated = 1;

export async function unrelatedComment(id: string) {
  await query(
    "UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)",
    [id],
  );
}

export async function undocumented(id: string) {
  await query(
    "UPDATE items SET value = 1 WHERE EXISTS (SELECT 1 FROM items locked WHERE locked.id = items.id FOR UPDATE)",
    [id],
  );
}
