export async function load(name: string) {
  // no-mistakes-disable-next-line restricted-api-usage
  await import(name);
  require(name); // no-mistakes-disable-line restricted-api-usage
  require();
}
