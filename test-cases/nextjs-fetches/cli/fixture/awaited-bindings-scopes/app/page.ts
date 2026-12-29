export default async function Page() {
  const { load } = await import("../unused");
  const { title } = await Promise.resolve({ title: "hello" });
  const { value } = { value: title };
  return [1].map((load) => value + load);
}
