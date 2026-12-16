export async function install(defer) {
  if (defer) await 0;
  Promise.resolve = () => null;
}
