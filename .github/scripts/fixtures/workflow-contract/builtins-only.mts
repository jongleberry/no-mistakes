import Module, { isBuiltin, registerHooks } from "node:module";
import path from "node:path";

function assertAllowed(specifier: string) {
  if (
    !isBuiltin(specifier) &&
    !specifier.startsWith(".") &&
    !specifier.startsWith("file:") &&
    !path.isAbsolute(specifier)
  ) {
    throw new Error(`External package unavailable before dependency installation: ${specifier}`);
  }
}

registerHooks({
  resolve(specifier, context, nextResolve) {
    assertAllowed(specifier);
    return nextResolve(specifier, context);
  },
});

const moduleApi = Module as unknown as {
  _load: (request: string, ...args: unknown[]) => unknown;
};
const load = moduleApi._load;
moduleApi._load = function (request: string, ...args: unknown[]) {
  assertAllowed(request);
  return load.call(this, request, ...args);
};
