import { describe, test } from "node:test";

describe("directions", undefined, () => {
  test("left", null, () => turn());
  test("right", undefined, () => turn());
  test("ahead", void 0, () => turn());
});

{
  const undefined = () => stop();
  test("behind", undefined, () => turn());
}
