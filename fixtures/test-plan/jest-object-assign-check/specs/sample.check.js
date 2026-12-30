test("loads dynamically", async () => {
  const mod = await import("./helper.js");
  expect(mod.value).toBe(1);
});
