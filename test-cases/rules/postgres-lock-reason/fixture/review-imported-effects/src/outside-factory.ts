export async function beginTransaction(_options: { isolationLevel: string }) {
  return {
    query: async (_sql: string) => undefined,
    commit: async () => undefined,
  };
}
