import { test } from "vitest";test("first catalog read", () => { readCatalog(); }); // no-mistakes-disable-next-line test-no-duplicate-bodies: deliberate repeated case test("deliberate repeated case", () => { readCatalog(); });
test("second catalog read", () => { readCatalog(); });
