describe("steps", () => {
  test("full", () => { a(); b(); c(); });
  test("first", () => { a(); });
  test("fork", () => { a(); d(); });
  test("pair", () => { a(); b(); });
  // no-mistakes-disable-next-line test-no-duplicate-bodies: alternate setup
  test("hidden", () => { a(); b(); c(); });
  test("repeat", () => { a(); b(); c(); });
  test("other", () => { z(); });
});
describe("separate", () => {
  test("outside", () => { a(); b(); c(); d(); });
});
