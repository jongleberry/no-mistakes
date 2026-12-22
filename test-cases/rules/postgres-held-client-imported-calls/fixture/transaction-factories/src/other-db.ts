export async function beginTransaction() {
  const run = async (_sql: string, _params?: unknown[]) => ({ rows: [] });
  return Object.assign(run, {
    commit: async () => {},
    rollback: async () => {},
    [Symbol.asyncDispose]: async () => {},
  });
}
