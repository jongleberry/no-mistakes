import { expect, test } from "vitest";
import { z as remote } from "https://esm.sh/@fixture/schema/v4";
import { extra } from "@fixture/schema-extra/v4";
import { local } from "./@fixture/schema/v4";

test("lookalike", () => {
  expect([extra, local, remote]).toHaveLength(3);
});
