it("lists the workflows", () => {
  const { workflows } = require("../tools/workflows");

  expect(workflows.length).toBeGreaterThan(0);
});
