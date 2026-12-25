import { login } from "./login";

test("logs in", () => expect(login()).toBe("ok"));
