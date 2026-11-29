declare const specifier: string;
const runner = require(specifier).test.extend({});
runner.skip("case", () => {});
