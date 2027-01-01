const entries = new Map<string, string>();
export function register(key: string, value: string) {
  entries.set(key, value);
}
register("alpha", "one");
