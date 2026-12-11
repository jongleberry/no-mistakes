import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const query = pool.query;

export async function loadOrder() {
  const client = await pool.connect();
  try {
    return await query.call(pool, "select 1");
  } finally {
    client.release();
  }
}

export async function direct() {
  const client = await pool.connect();
  try {
    return await pool.query.call(pool, "select 1");
  } finally {
    client.release();
  }
}

export async function spread(args) {
  const client = await pool.connect();
  try {
    return await query.call(...args);
  } finally {
    client.release();
  }
}

export async function opaque(target) {
  const client = await pool.connect();
  try {
    return await query.call(target, "select 1");
  } finally {
    client.release();
  }
}
