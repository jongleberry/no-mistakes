import { loadAudit, recordAudit } from "./audit";
import { auditPool, ordersPool } from "./db";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(ordersPool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    await loadAudit(auditPool, id);
    return recordAudit(id);
  });
}
