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

export async function parameterlessCallbackInvalidatesCaller() {
  await beginTransaction(async () => {
    await query("DROP INDEX scores_payload_uq");
  });
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function callerInvalidatesCallback() {
  await query("DROP INDEX scores_payload_uq");
  await beginTransaction(async (tx) => {
    await tx.query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
  });
}

export async function namedCallbackInvalidatesCaller() {
  async function removeIndex() {
    await query("DROP INDEX scores_payload_uq");
  }
  await beginTransaction(removeIndex);
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function opaqueSqlInvalidatesCaller(statement: string) {
  await beginTransaction(async (tx) => {
    await tx.query(statement);
  });
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function callbackFromCallInvalidatesCaller(makeRunner: () => () => Promise<void>) {
  await beginTransaction(makeRunner());
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function staticBlockInvalidatesCallback() {
  await beginTransaction(async (tx) => {
    let pending: Promise<unknown> | undefined;
    class Reset {
      static {
        pending = tx.query("DROP INDEX scores_payload_uq");
      }
    }
    await pending;
    await tx.query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
  });
}

export async function logicalCallbackInvalidatesCaller(
  preferred: (() => Promise<void>) | undefined,
  fallback: () => Promise<void>,
) {
  await beginTransaction(preferred ?? fallback);
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function transactionOptionsPreserveCatalog() {
  const tx = await beginTransaction({ isolationLevel: "read committed" });
  await tx.query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}

export async function callbackSearchPathInvalidatesCaller() {
  await beginTransaction(async (tx) => {
    await tx.query("SET SESSION search_path TO shadow, public");
  });
  await query("DELETE FROM scores WHERE payload IN (SELECT payload FROM scores WHERE balance > 0 AND payload IS NOT NULL FOR UPDATE)");
}
