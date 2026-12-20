export async function cached<T>(loader: () => Promise<T>): Promise<T> {
  return loader();
}
