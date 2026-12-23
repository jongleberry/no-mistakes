import { beginTransaction as elsewhere } from "../other-db";
import { beginTransaction, beginHeld, beginTwice } from "../db";
import { openScoped } from "@example/other-kit";

export async function sameNameOtherModule() {
  await using transaction = await elsewhere();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function sameNameOtherPackage() {
  await using transaction = await openScoped();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function parameterShadowsFactory(beginTransaction: () => Promise<never>) {
  await using transaction = await beginTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function writeOnUnconfiguredClient() {
  await using transaction = await beginHeld();
  await transaction.client.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function writeOnOtherProperty() {
  await using transaction = await beginTransaction();
  await transaction.replica.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function localFunctionShadowsFactory() {
  async function beginTransaction(): Promise<never> {
    throw new Error("local");
  }
  await using transaction = await beginTransaction();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function noFactoryAtAll(transaction: { query(sql: string): Promise<void> }) {
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}

export async function disagreeingEntries() {
  await using transaction = await beginTwice();
  await transaction.query("EXPLAIN ANALYZE DELETE FROM users");
}
