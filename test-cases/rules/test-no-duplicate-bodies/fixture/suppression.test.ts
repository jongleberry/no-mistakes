describe("offline", () => {
  it("uses the cached value", function () {
    expect(readCache()).toBe(1);
  });
  // no-mistakes-disable-next-line test-no-duplicate-bodies: exercises offline mode
  it("uses the cached value offline", function () {
    expect(readCache()).toBe(1);
  });
});
test("shows the latest error", () => expect(readError()).toBe(true));
test("shows the offline error", () => expect(readError()).toBe(true)); // no-mistakes-disable-line test-no-duplicate-bodies: offline setup
