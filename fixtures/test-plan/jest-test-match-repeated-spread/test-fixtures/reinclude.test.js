import { value } from "../src/shared";
test("re-included by repeated spread", () => expect(value).toBe(1));
