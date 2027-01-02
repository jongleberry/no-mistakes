export async function read(_sql: string, _params?: unknown[]): Promise<{ items: Array<{ id: string }>; next?: string }> {
  return { items: [] };
}

export async function write(_sql: string, _params?: unknown[]): Promise<void> {}

export async function withTransaction<T>(fn: (tx: { run: (sql: string) => Promise<void> }) => Promise<T>): Promise<T> {
  return fn({ run: async () => {} });
}
