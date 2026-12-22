import { value } from "../src/shared";
test("fixture kept when dynamic", () => expect(value).toBe(1));
