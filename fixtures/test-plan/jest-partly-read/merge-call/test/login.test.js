import { login } from "@app/login";

test("logs in", () => expect(login()).toBe("ok"));
