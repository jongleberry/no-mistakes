export async function save(id) {
  await update(id);
  return await fetch("/status");
}
