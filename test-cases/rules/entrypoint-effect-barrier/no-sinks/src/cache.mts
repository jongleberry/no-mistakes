export function cached<T>(key: string, loader: () => Promise<T>) {
  void key;
  return loader();
}
