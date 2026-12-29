export function cached(key: string, load: () => Promise<string>) {
  return load();
}
