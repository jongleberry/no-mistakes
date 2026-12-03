async function dependent() {
  const { key } = await first();
  await second(key);
  await third();
}
async function conditional(flag) {
  await first();
  await second(flag ? "a" : "b");
  await third();
}
async function flow(flag) {
  await first();
  if (flag) await second();
  await third();
}
async function separate() {
  let result;
  result = await first();
  await second(result);
  await third();
}
async function suppressed() {
  // no-mistakes-disable-next-line no-sequential-independent-awaits -- prescribed order
  await first();
  await second();
  await third();
}
