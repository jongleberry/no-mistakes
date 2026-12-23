import * as db from "../db";
import { beginHeld, type Transaction } from "../db";

export async function parenthesizedCall() {
  const transaction = await (beginHeld());
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function parenthesizedAwait() {
  const transaction = (await beginHeld());
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function castCall() {
  const transaction = await (beginHeld() as Promise<Transaction>);
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function castResult() {
  const transaction = (await beginHeld()) as Transaction;
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function namespaceMember() {
  const transaction = await db.beginHeld();
  try {
    await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}
