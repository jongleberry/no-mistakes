export async function withTransaction<T>(_pool: unknown, fn: () => Promise<T>): Promise<T> {
  return fn();
}
