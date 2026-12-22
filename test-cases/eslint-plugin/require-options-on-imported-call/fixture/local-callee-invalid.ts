declare const model: string;
declare function defaultHelper(options: object): void;

type Helper = (options: object) => void;
type Deps = {
  createSyntheticResponse: Helper;
  ai: { createSyntheticResponse: Helper };
};

// Direct parameter (function declaration)
export function runDecl(createSyntheticResponse: Helper) {
  return createSyntheticResponse({ model });
}

// Parameter with default value
export function runDefaulted(createSyntheticResponse: Helper = defaultHelper) {
  return createSyntheticResponse({ model });
}

// Direct parameter (arrow function and function expression)
export const runArrow = (createSyntheticResponse: Helper) => createSyntheticResponse({ model });
export const runExpr = function (createSyntheticResponse: Helper) {
  return createSyntheticResponse({ model });
};

// Class method and constructor parameters
export class Runner {
  constructor(createSyntheticResponse: Helper) {
    createSyntheticResponse({ model });
  }
  run(createSyntheticResponse: Helper) {
    return createSyntheticResponse({ model });
  }
}

// Destructured directly in parameter list (plain and renamed)
export function runParamDestruct({ createSyntheticResponse }: Deps) {
  return createSyntheticResponse({ model });
}
export function runParamRenamed({ createSyntheticResponse: invoke }: Deps) {
  return invoke({ model });
}

// Destructured from parameter inside function body
export function runWithDeps(deps: Deps) {
  const { createSyntheticResponse } = deps;
  return createSyntheticResponse({ model });
}

// Renamed destructure from parameter
export function runWithRenamedDeps(deps: Deps) {
  const { createSyntheticResponse: invoke } = deps;
  return invoke({ model });
}

// Nested destructure from parameter
export function runWithNestedDeps(deps: Deps) {
  const {
    ai: { createSyntheticResponse },
  } = deps;
  return createSyntheticResponse({ model });
}

// Chained destructure and static property access from parameter
export function runWithChainedDeps(deps: Deps) {
  const { ai } = deps;
  const { createSyntheticResponse } = ai;
  return createSyntheticResponse({ model });
}

export function runWithPropertyDeps(deps: Deps) {
  const { createSyntheticResponse } = deps.ai;
  return createSyntheticResponse({ model });
}

// Array destructure from parameter
export function runWithTuple(fns: [Helper]) {
  const [createSyntheticResponse] = fns;
  return createSyntheticResponse({ model });
}

// Immutable alias, optional call, .call, .apply, comma callee
export function runCallForms(createSyntheticResponse: Helper) {
  const alias = createSyntheticResponse;
  alias({ model });
  createSyntheticResponse?.({ model });
  createSyntheticResponse.call(null, { model });
  createSyntheticResponse.apply(null, [{ model }]);
  (0, createSyntheticResponse)({ model });
}

// Nested arrow, code after exit, finally
export function runNestedAndExits(createSyntheticResponse: Helper) {
  const nested = () => createSyntheticResponse({ model });
  nested();
  try {
    return 1;
  } finally {
    createSyntheticResponse({ model });
  }
}

export function runAfterReturn(createSyntheticResponse: Helper) {
  return;
  createSyntheticResponse({ model });
}
