describe("solo", () => {
  test("short", () => {
    onlyStepA();
  });
  test("long", () => {
    onlyStepA();
    onlyStepB();
  });
});
