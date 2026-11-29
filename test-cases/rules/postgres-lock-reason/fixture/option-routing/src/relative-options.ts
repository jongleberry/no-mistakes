import { query } from "@example/db";
import { beginTransaction as provisionalFactory } from "./db/factory";
import { beginTransaction as unprovenFactory } from "./outside/factory";

export async function routedInline() {
  const tx = await provisionalFactory({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await query("SELECT pg_advisory_xact_lock(1)", { executor: tx });
}

export async function routedOptionsAlias() {
  const tx = await provisionalFactory({ isolationLevel: "serializable" });
  const options = { executor: tx };
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await query("SELECT pg_advisory_xact_lock(2)", options);
}

export async function routedOutsidePackage() {
  const tx = await unprovenFactory({ isolationLevel: "serializable" });
  // lock-reason: category: ux; prevents: duplicate actions; writer: request retry
  await query("SELECT pg_advisory_xact_lock(3)", { executor: tx });
}
