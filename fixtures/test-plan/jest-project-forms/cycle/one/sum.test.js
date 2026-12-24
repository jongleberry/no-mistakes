// `one` lists projects and is not one of them, so Jest never runs this.
const sum = require("../two/sum");

test("adds", () => expect(sum(1, 2)).toBe(3));
