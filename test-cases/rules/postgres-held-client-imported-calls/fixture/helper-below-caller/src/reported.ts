import { pool } from "./db";
import { withTransaction } from "./tx";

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
