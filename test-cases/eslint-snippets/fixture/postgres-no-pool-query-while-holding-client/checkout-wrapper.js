import { Pool } from "pg";
import { borrow } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

function load(p) {
  return borrow(p);
}

function loadSpread(values) {
  return borrow(...values);
}

export async function direct(values) {
  const client = await pool.connect();
  try {
    return await borrow(...values);
  } finally {
    client.release();
  }
}

export async function loadOrder() {
  const client = await pool.connect();
  try {
    await loadSpread([pool]);
    return await load(pool);
  } finally {
    client.release();
  }
}
