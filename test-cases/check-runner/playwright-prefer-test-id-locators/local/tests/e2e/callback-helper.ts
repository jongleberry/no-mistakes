export async function test(title, body) {
  await body(title);
}
