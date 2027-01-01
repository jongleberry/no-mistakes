export async function read() {
  return await fetch("/status");
}
