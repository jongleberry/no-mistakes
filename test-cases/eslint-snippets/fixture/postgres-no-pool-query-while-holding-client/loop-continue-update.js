import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function forUpdateContinue(run) {
  const client = await pool.connect();
  try {
    for (; run; await pool.query("select 1")) {
      continue;
    }
  } finally {
    client.release();
  }
}

export async function forUpdateCheckout() {
  let client;
  for (let i = 0; i < 1; client = await pool.connect(), i += 1) {}
  try {
    return await pool.query("select 1");
  } finally {
    client?.release();
  }
}

export async function doWhileTestCheckout() {
  let client;
  do {} while (((client = await pool.connect()), false));
  try {
    return await pool.query("select 1");
  } finally {
    client?.release();
  }
}

export async function whileTestBackedge() {
  let client;
  while ((await pool.query("select 1")).rowCount) {
    client = await pool.connect();
    continue;
  }
  client?.release();
}
