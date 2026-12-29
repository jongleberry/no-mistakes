import { beforeEach, describe, mock, test } from "bun:test";
import { browse } from "./bins";
function replace() {
  mock.module("./bins", () => ({ browse: () => ["clay"] }));
}
describe("shared placement", () => {
  beforeEach(() => {
    mock.module("./bins", () => ({ browse: mock(() => []) }));
  });
  if (process.env.USE_HOOK) beforeEach(replace);
  test("uncertain placement", () => browse());
});
