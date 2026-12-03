import sql from "sql-template-strings";

function chooseSql(enabled: boolean) {
  return enabled ? "SELECT id FROM users" : "SELECT id FROM orders";
}

export function read(client: { query: (request: { text: unknown }) => void }, enabled: boolean) {
  const statement = sql`SELECT `;
  statement.append("id FROM users");
  client.query({ text: enabled ? statement : "SELECT id FROM orders" });
  client.query({ text: enabled ? unknownSql : "SELECT id FROM orders" });
  client.query({ text: chooseSql(enabled) });
}
