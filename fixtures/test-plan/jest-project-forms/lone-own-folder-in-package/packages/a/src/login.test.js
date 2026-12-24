const login = require("./login");

test("logs in", () => expect(login("ada")).toBe("ada"));
