it("lists the workflows", () => {
  const { workflows } = require("../tools/names");

  expect(workflows).toHaveLength(2);
});
