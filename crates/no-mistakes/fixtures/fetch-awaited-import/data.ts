export async function load() {
  const { read } = await (import('./endpoint'));
  return read();
}
