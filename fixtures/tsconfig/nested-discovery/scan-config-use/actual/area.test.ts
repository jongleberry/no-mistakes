test("actual", async () => {
  const { Shape } = await vi.importActual("@shapes/shape");
  expect(new Shape().sides).toBe(4);
});
