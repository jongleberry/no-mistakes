export async function notify(id: string) {
  return fetch("https://example.invalid/orders/" + id);
}
