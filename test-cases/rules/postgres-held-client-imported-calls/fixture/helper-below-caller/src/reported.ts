import type { PoolClient } from "pg";
import { pool } from "./db";
import { withTransaction } from "./tx";

type Send = (url: string) => Promise<void>;

const arrowAbove = async (url: string) => {
  await fetch(url);
};

const expressionAbove = async function (url: string) {
  await fetch(url);
};

export async function checkoutAbove(url: string) {
  const client = await pool.connect();
  await arrowAbove(url);
  await expressionAbove(url);
  client.release();
}

export async function transactionAbove(url: string) {
  await withTransaction(pool, async () => {
    await arrowAbove(url);
    await expressionAbove(url);
  });
}

export async function checkoutBelow(url: string) {
  const client = await pool.connect();
  await arrowBelow(url);
  await expressionBelow(url);
  await declaredBelow(url);
  await exportedBelow(url);
  await queryBelow();
  client.release();
}

export async function transactionBelow(url: string) {
  await withTransaction(pool, async () => {
    await arrowBelow(url);
    await expressionBelow(url);
    await declaredBelow(url);
    await exportedBelow(url);
    await queryBelow();
  });
}

const arrowBelow = async (url: string) => {
  await fetch(url);
};

const expressionBelow = async function (url: string) {
  await fetch(url);
};

async function declaredBelow(url: string) {
  await fetch(url);
}

export const exportedBelow = async (url: string) => {
  await fetch(url);
};

// A `let` below its caller was followed before the `const` forms were.
export async function checkoutLetBelow(url: string) {
  const client = await pool.connect();
  await letBelow(url);
  client.release();
}

let letBelow = async (url: string) => {
  await fetch(url);
};

const queryBelow = async () => {
  await pool.query("select 1");
};

export async function localTransactionBelow(url: string) {
  await runInTransactionBelow(async () => {
    await fetch(url);
  });
}

export async function localTransactionQueryBelow() {
  await runInTransactionQueryBelow(async () => {
    await pool.query("select 1");
  });
}

const runInTransactionBelow = async (fn: (client: PoolClient) => Promise<void>) => {
  const client = await pool.connect();
  try {
    await fn(client);
  } finally {
    client.release();
  }
};

const runInTransactionQueryBelow = async (fn: (client: PoolClient) => Promise<void>) => {
  const client = await pool.connect();
  try {
    await fn(client);
  } finally {
    client.release();
  }
};

export async function wrappedBelow(url: string) {
  const client = await pool.connect();
  await notifySatisfies(url);
  await notifyAs(url);
  client.release();
}

const notifySatisfies = (async (url) => {
  await fetch(url);
}) satisfies Send;

const notifyAs = (async (url) => {
  await fetch(url);
}) as Send;
