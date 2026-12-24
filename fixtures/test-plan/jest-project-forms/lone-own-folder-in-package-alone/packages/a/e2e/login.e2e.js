const login = require("../src/login");

test("logs in", () => expect(login("ada")).toBe("ada"));
