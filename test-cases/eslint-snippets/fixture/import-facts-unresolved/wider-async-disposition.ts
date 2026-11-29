import { run } from "@example/jobs";
import * as vitestNs from "vitest";

var { expect } = require("vitest");

export async function runExpects() {
  await expect(run()).resolves.toBe(1);
  await (0, vitestNs).expect(run()).resolves.toBe(2);
}
