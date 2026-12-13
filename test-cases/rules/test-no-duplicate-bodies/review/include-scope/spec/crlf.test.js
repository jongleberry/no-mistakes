const example = "// no-mistakes-disable-next-line test-no-duplicate-bodies";
test("first", () => checkValue());
// no-mistakes-disable-next-line test-no-duplicate-bodies: intentional repetition
test("hidden", () => checkValue());
test("last", () => checkValue());
