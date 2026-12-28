import { beforeEach, describe, it, mock, test } from "bun:test";
function setup() { mock.module("./a", () => ({})); }
const load = async () => { await import("./a"); };
async function other() { await import("./a"); }
describe("suite", () => {
  beforeEach(setup);
  test("named", load);
  it("also called directly", other);
});
await other();
