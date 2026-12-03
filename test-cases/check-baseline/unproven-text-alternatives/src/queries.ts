import sql from "sql-template-strings";

export function read(client: { query: (request: { text: unknown }) => void }, enabled: boolean) {
  const statement = sql`SELECT `;
  statement.append("id FROM users");
  client.query({ text: enabled ? statement : "SELECT id FROM orders" });
  client.query({ text: enabled ? unknownSql : "SELECT id FROM orders" });
}
