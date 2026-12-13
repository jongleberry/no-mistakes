// no-mistakes-disable-file test-no-duplicate-bodies: intentional mirror
describe("alpha", () => { test("shared", () => { runSuppressedAlpha(); }); }); describe("beta", () => { test("shared", () => { runSuppressedBeta(); }); });
