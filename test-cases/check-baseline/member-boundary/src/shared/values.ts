const label = "display label";
export { label };
export const sql = "SELECT 1";
export const opaque = process.env.SQL;
client.query("SELECT 2");
export function nested() { const opaque = "label"; return opaque; }
