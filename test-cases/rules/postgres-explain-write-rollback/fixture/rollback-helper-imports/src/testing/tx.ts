export async function withRolledBackTransaction(
  fn: (tx: { query(sql: string): Promise<void> }) => Promise<void>,
) {
  await fn({ async query() {} });
}
