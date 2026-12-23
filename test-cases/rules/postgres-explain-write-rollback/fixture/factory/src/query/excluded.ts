export async function outsideTheRule(client: { query(sql: string): Promise<void> }) {
  await client.query("EXPLAIN ANALYZE DELETE FROM users");
}
