import q from "./default-queue";
import { named } from "./queues";

function parameter(q: Set<string>) {
  q.add("parameter");
}

const arrow = (named: Set<string>) => named.add("arrow-parameter");

function destructured({ named }: Options) {
  named.add("destructured-parameter");
}

try {
  run();
} catch (q) {
  q.add("catch-binding");
}

for (const q of sets) q.add("for-of-variable");
for (const q in sets) q.add("for-in-variable");
for (let q = make(); q; q = next()) q.add("for-variable");

function functionName() {
  function q() {}
  q.add("function-name");
}

function className() {
  class named {}
  named.add("class-name");
}

const functionExpression = function q() {
  q.add("function-expression-name");
};

const classExpression = class named {
  method() {
    named.add("class-expression-name");
  }
};

function localConst() {
  const q = new Set<string>();
  q.add("local-const");
}

function localVar() {
  q.add("hoisted-var");
  var q = new Set<string>();
}

switch (kind) {
  case "a":
    const named = new Set<string>();
    break;
  case "b":
    named.add("switch-shared-scope");
}

class Holder {
  static {
    const q = new Set<string>();
    q.add("static-block-local");
  }
}

const local = new Set<string>();
function other(local: Set<string>) {
  local.add("not-imported");
}

q.add("after-scopes");
named.add("after-scopes-named");
