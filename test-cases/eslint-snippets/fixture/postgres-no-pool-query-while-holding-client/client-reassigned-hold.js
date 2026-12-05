import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function reassignedHold() {
  let client = await primary.connect();
  const original = client;
  client = await audit.connect();
  client.release();
  try {
    return await primary.query("select 1");
  } finally {
    original.release();
  }
}

export async function replacementRelease() {
  let client = await primary.connect();
  const original = client;
  client = { release() {} };
  client.release();
  try {
    return await primary.query("select 1");
  } finally {
    original.release();
  }
}
