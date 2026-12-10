test("runs once", () => {
  function resolve() {
    return
    getResult();
  }
  expect(resolve()).toBeUndefined();
});
test("returns the result", () => {
  function resolve() {
    return getResult();
  }
  expect(resolve()).toBeUndefined();
});

test("keeps spaces in a literal", () => expect(label()).toBe("a b"));
test("uses a compact literal", () => expect(label()).toBe("ab"));

function registerCustomCases(test) {
  test("custom callback", () => expect(readPage()).toEqual([]));
}

it.each(["small", "large"])("each tile %s", () => expect(readPage()).toEqual([]));

test("top-level shorter body", () => {
  openWindow();
});
test("top-level longer body", () => {
  openWindow();
  closeWindow();
});

test.skip(`updates the clipboard`, () => {
  "use strict";
  writeClipboard();
});
test("has an empty body", () => {});
test("has an indirect body", checkClipboard);
describe("a concise suite", () => registerClipboardTests());
