"use strict";

const { createNullishState } = require("./react-nullish-scope");

// Reads the file twice. The first reading knows only the types written on a binding. The second
// also takes props from `FC<Props>`, `memo<Props>`, `Readonly<Props>` and the like. A value that
// only the second can see counts when it is proven a ReactNode; otherwise the rule stays silent.
function createNullishReadings(context) {
  const written = createNullishState(context);
  const library = createNullishState(context);
  function both(read) {
    read(written);
    read(library);
  }
  return {
    defineVariable: (node) => both((state) => state.defineVariable(node)),
    enterFunction: (node) => both((state) => state.enterFunction(node)),
    finishLoop: () => both((state) => state.finishLoop()),
    popScope: () => both((state) => state.popScope()),
    pushScope: (kind, pattern) => both((state) => state.pushScope(kind, pattern)),
    shadowName: (name) => both((state) => state.shadowName(name)),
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
