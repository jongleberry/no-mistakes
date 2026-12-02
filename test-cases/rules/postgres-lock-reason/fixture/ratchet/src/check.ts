import { query } from "@example/db";

export async function claimJob(id: number) {
  // reviewed-lock: prevents: overlapping requests; writer: worker retry
  await query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [id]);
  await query("SELECT id FROM jobs WHERE id = $1 FOR UPDATE", [id]);
}
