declare const specifier: string;
const runner = (0, require(specifier));
runner.test.sequential("case", () => {});
