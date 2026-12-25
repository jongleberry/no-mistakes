vi.mock("./price", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./price")>();
  const again = (await importOriginal()) as typeof import("./price");
  return { ...actual, ...again, price: () => 5 };
});
