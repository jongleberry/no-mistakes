export function withTx<T>(callback: () => Promise<T>) {
  return callback()
}
