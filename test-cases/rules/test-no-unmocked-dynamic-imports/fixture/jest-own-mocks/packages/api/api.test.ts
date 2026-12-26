test("loads", async () => {
  await import("external-lib");
  await import("other-lib");
});
