declare const specifier: string;
const runner = (0, require(specifier));
runner.test.sequential("case", () => {});

const plain = require(specifier);
(0, plain).sequential("sequence receiver", () => {});
