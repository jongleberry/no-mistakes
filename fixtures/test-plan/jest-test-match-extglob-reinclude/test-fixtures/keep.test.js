import { value } from "../src/shared";
test("re-included by extglob", () => expect(value).toBe(1));
