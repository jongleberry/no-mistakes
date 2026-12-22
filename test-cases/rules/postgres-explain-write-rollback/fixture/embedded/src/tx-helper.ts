export async function runRolledBack<T>(
  _label: string,
  fn: (tx: import("@acme/db").PoolClient) => Promise<T>,
): Promise<T> {
  throw new Error(`stub ${_label} ${String(fn)}`);
}
