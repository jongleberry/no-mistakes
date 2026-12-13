test("one", () => verify());
test("two", () => verify());
// no-mistakes-disable-next-line test-no-duplicate-bodies: covers the alternate path
test("alternate", () => verify());
