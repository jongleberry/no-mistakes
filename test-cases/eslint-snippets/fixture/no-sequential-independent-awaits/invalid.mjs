async function load() {
  let result;
  const { value } = await first();
  result = await second();
  await third();
  await fourth();
  return [value, result];
}
async function refresh() {
  await first();
  await second();
  await third();
}
async function overwrite() {
  let result;
  result = await first();
  result = await second();
  await third();
  return result;
}
