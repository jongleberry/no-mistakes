import { Pool } from "pg";
import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

const pool = new Pool({ host: "example.invalid" });

export async function twoHeldEndOnlyFirst() {
  await using first = await beginTransaction();
  await using second = await beginTransaction();
  await finalize(first);
  await send();
  void second;
}

export async function endsDifferentParam(otherTx: unknown) {
  await using query = await beginTransaction();
  await finalize(otherTx);
  await send();
}

export async function shadowedInnerTransaction() {
  await using query = await beginTransaction();
  {
    await using query = await beginTransaction();
    await finalize(query);
  }
  await send();
}

export async function shadowedInnerNonTransaction(otherTx: unknown) {
  await using query = await beginTransaction();
  {
    const query = otherTx;
    await finalize(query);
  }
  await send();
}

export async function shadowedInnerReassignment(otherTx: unknown) {
  let query = await beginTransaction();
  {
    let query = otherTx;
    query = otherTx;
    void query;
  }
  await send();
  void query;
}

export async function poolClientDoesNotClearHeldTransaction() {
  await using query = await beginTransaction();
  const client = await pool.connect();
  await finalize(client);
  await send();
  client.release();
}

export async function shadowedLocalHelper() {
  const finalize = async (_tx: unknown) => {};
  await using query = await beginTransaction();
  await finalize(query);
  await send();
}

export async function externalCallInEndHelperArg() {
  await using query = await beginTransaction();
  await finalize(query, await send());
}

export async function shadowedReleaseStatement(otherClient: { release(): void }) {
  await using query = await beginTransaction();
  {
    const query = otherClient;
    query.release();
  }
  await send();
}

export async function shadowedReleaseNested(otherClient: { release(): void }) {
  await using query = await beginTransaction();
  {
    const query = otherClient;
    void query.release();
  }
  await send();
}
