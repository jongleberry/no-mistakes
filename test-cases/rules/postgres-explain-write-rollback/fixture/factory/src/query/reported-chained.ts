import { beginHeld } from "../db";

declare const fallback: () => never;
declare function pick(handle: unknown): never;

export async function chainedThen() {
  const transaction = await beginHeld().then(pick);
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function chainedCatch() {
  const transaction = await beginHeld().catch(fallback);
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function chainedFinally() {
  const transaction = await beginHeld().finally(fallback);
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function methodOnTheResult() {
  const transaction = await beginHeld().unwrap();
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function resultCalled() {
  const transaction = await beginHeld()();
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}
