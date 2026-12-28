import { test, setDefaultTimeout, setDefaultTimeout as setLimit } from "bun:test";

setDefaultTimeout(60000);
test("control", () => {}, 60000);
setLimit(45000);
setLimit(5000);

function local(setDefaultTimeout: (ms: number) => void) {
  setDefaultTimeout(60000);
}
