vi.mock(import("./price"), async (importOriginal) => {
  const actual = await importOriginal();
  return { ...actual, price: () => 5 };
});
