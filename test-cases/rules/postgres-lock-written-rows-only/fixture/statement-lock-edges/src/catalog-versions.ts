import { beginTransaction, query } from "@example/db";

export async function catalogPreserved(drop: boolean) {
  await query(drop ? "SELECT 1" : "SELECT 2");
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
}

export async function catalogInvalidated(drop: boolean) {
  await query(drop ? "DROP INDEX scores_payload_uq" : "SELECT 1");
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
}

export async function schemaInvalidated(drop: boolean) {
  await query(drop ? "DROP SCHEMA public CASCADE" : "SELECT 1");
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
}

export async function callbackPreserved() {
  await beginTransaction(async function (tx) {
    await tx.query("SELECT 1");
  });
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
}

export async function callbackInvalidated() {
  await beginTransaction(async (tx) => {
    await beginTransaction(async (inner) => {
      await inner.query("DROP INDEX scores_payload_uq");
    });
    await tx.query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
  });
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE payload IS NOT NULL FOR UPDATE)");
}
