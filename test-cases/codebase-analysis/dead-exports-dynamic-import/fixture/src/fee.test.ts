jest.mock("./fee");

// Outside a mock factory, this is how a test reaches the real export.
const { waiver } = jest.requireActual<typeof import("./fee")>("./fee");

test("waiver", () => {
  expect(waiver(1)).toBe(-1);
});
