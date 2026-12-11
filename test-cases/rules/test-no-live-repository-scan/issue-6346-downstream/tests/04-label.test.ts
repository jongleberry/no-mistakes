import { expect, test } from "vitest";
import * as bundle from "@scan/bundle.js";

test("has a bundle extension", () => expect(bundle.extension).toBe(".bundle"));
