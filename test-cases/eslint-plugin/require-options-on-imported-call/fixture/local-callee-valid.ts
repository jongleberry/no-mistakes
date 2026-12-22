import { createSyntheticResponse as importedHelper } from "@fixture/ai";
import * as aiNs from "@fixture/ai";

declare const model: string;
declare const userId: string;
declare function makeDeps(): { createSyntheticResponse: (options: object) => void };
declare function fallback(options: object): void;
declare const createSyntheticResponseGlobal: (options: object) => void;

type Helper = (options: object) => void;
type Deps = {
  createSyntheticResponse: Helper;
};

// Clean twins with required option present
export function validParam(createSyntheticResponse: Helper) {
  return createSyntheticResponse({ model, safety_identifier: userId });
}

export function validDeps(deps: Deps) {
  const { createSyntheticResponse } = deps;
  return createSyntheticResponse({ model, safety_identifier: userId });
}

export function validRenamed({ createSyntheticResponse: invoke }: Deps) {
  return invoke({ model, safety_identifier: userId });
}

// Imported bindings must NEVER match localNamePatterns
export function excludedImports() {
  importedHelper({ model });
  aiNs.createSyntheticResponse({ model });
  const { createSyntheticResponse: cjsHelper } = require("@fixture/ai");
  cjsHelper({ model });
}

// Global bindings must NEVER match localNamePatterns
export function excludedGlobals() {
  createSyntheticResponse({ model });
  globalThis.createSyntheticResponse({ model });
  const { createSyntheticResponse: fromGlobal } = globalThis;
  fromGlobal({ model });
  void createSyntheticResponseGlobal;
}

// Local function declarations, const lambdas, and non-parameter destructures must NOT match
function localCreateSyntheticResponse(options: object) {
  return options;
}
export function excludedLocals() {
  localCreateSyntheticResponse({ model });
  const createSyntheticResponse = (options: object) => options;
  createSyntheticResponse({ model });
  const { createSyntheticResponse: fromCall } = makeDeps();
  fromCall({ model });
}

// Shadowed inner local, reassigned param, reassigned destructure, reassigned deps
export function excludedShadowedAndReassigned(createSyntheticResponse: Helper, deps: Deps) {
  {
    const createSyntheticResponse = fallback;
    createSyntheticResponse({ model });
  }
  createSyntheticResponse = fallback;
  createSyntheticResponse({ model });

  deps = makeDeps();
  const { createSyntheticResponse: fromReassignedDeps } = deps;
  fromReassignedDeps({ model });
}

export function excludedReassignedDestructure(deps: Deps) {
  let { createSyntheticResponse } = deps;
  createSyntheticResponse = fallback;
  createSyntheticResponse({ model });
}

// Defaulted renamed destructure may invoke fallback
export function excludedDefaultedRename(deps: Deps) {
  const { createSyntheticResponse: invoke = fallback } = deps;
  invoke({ model });
}

// Defaulted intermediate object destructure is not proven parameter-derived
export function excludedDefaultedIntermediate(
  deps: { ai?: { createSyntheticResponse: Helper } },
  fallbackAi: { createSyntheticResponse: Helper },
) {
  const { ai = fallbackAi } = deps;
  const { createSyntheticResponse } = ai;
  createSyntheticResponse({ model });
}

// Catch binding and direct member call (not local callee identifier)
export function excludedOtherShapes(deps: Deps) {
  try {
    deps.createSyntheticResponse({ model });
  } catch (createSyntheticResponse) {
    if (typeof createSyntheticResponse === "function") {
      createSyntheticResponse({ model });
    }
  }
}

// Suppression
export function suppressedParam(createSyntheticResponse: Helper) {
  // no-mistakes-disable-next-line require-options-on-imported-call
  return createSyntheticResponse({ model });
}
