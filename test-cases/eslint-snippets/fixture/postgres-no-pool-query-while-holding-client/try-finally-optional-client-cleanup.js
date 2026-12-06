import { Pool } from "pg";

const primary = new Pool({ host: "primary.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder() {
  const mainClient = await primary.connect();
  let auditClient;
  try {
    auditClient = await audit.connect();
    await auditClient.query("select 1");
  } finally {
    await auditClient?.query("select 1");
    auditClient?.release();
    mainClient.release();
  }
}
