test("on demand", async () => {
  const { lazy } = await import("./lazy");
  return lazy;
});
