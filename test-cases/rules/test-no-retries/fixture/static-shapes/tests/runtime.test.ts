import { test as bunCase } from "bun:test";
import nodeCase from "node:test";

bunCase("retry failed requests", () => {}, { retry: 3 });
nodeCase("runner has no retry option", { retry: 3 }, () => {});
