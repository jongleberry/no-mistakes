import { expect, test } from "vitest";
import { z as remote } from "https://esm.sh/zod/v4";
import { extra } from "zod-extra/v4";
import { local } from "./zod/v4";

test("lookalike", () => {
  expect([extra, local, remote]).toHaveLength(3);
});
