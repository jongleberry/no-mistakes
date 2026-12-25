export async function withRollback(
  fn: (tx: { query(sql: string): Promise<void> }) => Promise<void>,
) {
  await fn({ async query() {} });
}
