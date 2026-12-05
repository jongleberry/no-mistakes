import { Pool } from "pg";
import { borrow } from "./order-lines";

const poolA = new Pool({ host: "a.example.invalid" });
const poolB = new Pool({ host: "b.example.invalid" });

function load(p) {
  return borrow(p);
}

export async function direct() {
  const client = await poolA.connect();
  try {
    return await borrow(poolB);
  } finally {
    client.release();
  }
}

export async function wrapped() {
  const client = await poolA.connect();
  try {
    return await load(poolB);
  } finally {
    client.release();
  }
}
