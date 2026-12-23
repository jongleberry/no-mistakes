"use strict";

const { createNullishState } = require("./react-nullish-scope");

// Reads the file twice. The first reading knows only the types written on a binding. The second
// also takes props from `FC<Props>`, `memo<Props>`, `Readonly<Props>` and the like. A value that
// only the second can see counts when it is proven a ReactNode; otherwise the rule stays silent.
function createNullishReadings(context) {
  const written = createNullishState(context);
  const library = createNullishState(context);
  const both = Object.fromEntries(
    Object.keys(written).map((method) => [
      method,
      (...args) => {
        written[method](...args);
        library[method](...args);
      },
    ]),
  );
  return {
    ...both,
    setFacts(facts) {
      written.setFacts(facts);
      library.setFacts({ ...facts, libraryTypes: true });
    },
    expressionStatus(node) {
      const status = written.expressionStatus(node);
      if (status !== "no") return status;
      return library.expressionStatus(node) === "yes" ? "yes" : "no";
    },
  };
}

module.exports = { createNullishReadings };
