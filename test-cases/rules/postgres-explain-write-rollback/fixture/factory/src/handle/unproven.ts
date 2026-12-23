import { beginHeld, beginUnlisted } from "@acme/db";

export async function varBinding() {
  var transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function assignedLater() {
  let transaction;
  transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function fallbackValue(held?: never) {
  const transaction = held ?? (await beginHeld());
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function chainedFactory() {
  const transaction = await beginHeld().catch(() => null!);
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function optionalFactory() {
  const transaction = await beginHeld?.();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function eitherFactory(flag: boolean) {
  const transaction = await (flag ? beginHeld : beginUnlisted)();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function parameterHandle(transaction: Awaited<ReturnType<typeof beginHeld>>) {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}
