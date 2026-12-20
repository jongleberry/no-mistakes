export function cached<T>(loader: () => Promise<T>) {
  return loader();
}
