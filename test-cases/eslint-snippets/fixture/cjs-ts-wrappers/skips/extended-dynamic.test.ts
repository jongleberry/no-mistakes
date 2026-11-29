declare const specifier: string;
const runner = require(specifier).test.extend({});
runner.skip("case", () => {});
runner.concurrent.skip("parallel case", () => {});
runner["concurrent"].skip("computed case", () => {});
runner.custom.skip("unrelated case", () => {});
