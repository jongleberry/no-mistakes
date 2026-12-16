import { pool } from "./db";

export async function loop(validate) {
  let client;
  try {
    for (let x = (client = await pool.connect(), validate());;) {
      client.release();
      break;
    }
  } catch {
    await pool.query("loop throw");
  }
}

export async function ordinary(validate) {
  let client;
  try {
    const x = (client = await pool.connect(), validate());
    client.release();
  } catch {
    await pool.query("ordinary throw");
  }
}

export async function separate(validate) {
  try {
    const client = await pool.connect(), x = validate();
    client.release();
  } catch {
    await pool.query("separate throw");
  }
}

export async function released(validate) {
  let client;
  try {
    const x = (client = await pool.connect(), client.release(), validate());
  } catch {
    await pool.query("already released");
  }
}

export async function unrelated(lease) {
  let client;
  try {
    const x = (client = await pool.connect(), lease.release());
  } catch {
    await pool.query("unrelated release");
  }
}

export async function replaced(record, replacement) {
  let client = await pool.connect();
  const x = (record(client = replacement), client.release());
  await pool.query("replacement released");
}

export async function returned(validate) {
  let client;
  const alias = (validate(), client = await pool.connect());
  alias.release();
  await pool.query("released through result");
}
