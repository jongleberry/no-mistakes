// Outside `roots`, and no listed project covers this folder.
const sum = require("../src/sum");

test("adds", () => expect(sum(1, 2)).toBe(3));
