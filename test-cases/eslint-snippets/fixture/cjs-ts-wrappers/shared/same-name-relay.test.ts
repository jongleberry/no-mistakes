declare const specifier: string;
const { test: outer } = require(specifier);
const relay = outer;
{
  const outer = relay;
  outer("case", () => {});
}
