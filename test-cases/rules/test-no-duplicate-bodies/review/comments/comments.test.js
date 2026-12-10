const value = 1; /*
  // no-mistakes-disable-next-line test-no-duplicate-bodies: example inside a block comment
*/ test("first", () => verifyComment(value));
test("second", () => verifyComment(value));
// no-mistakes-disable-next-line test-no-duplicate-bodies: intentional comparison case
test("intentional", () => verifyComment(value));
