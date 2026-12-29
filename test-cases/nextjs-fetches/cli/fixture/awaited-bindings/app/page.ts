export default async function Page() {
  const { load: read } = await import("../data");
  return read();
}
