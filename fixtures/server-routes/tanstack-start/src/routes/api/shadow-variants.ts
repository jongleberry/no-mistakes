import { createFileRoute, Link } from "@tanstack/react-router";
import { createServerFileRoute } from "@tanstack/react-start/server";

export const unusedLink = Link;

const dynamicHandlers = {};
const dynamicKey = "GET";
const baseHandlers = {};
const notServerRoute = { methods: (_: unknown) => ({}) };

// Uninitialized variable declarator and var-scoped binding.
let uninitVar: string | undefined;
export const readUninit = () => uninitVar;

// Non-handler options, non-object server, missing handlers, spread, computed and unknown keys.
createFileRoute("/api/non-obj")(42);
createFileRoute("/api/bad-server")({ server: 42 });
createFileRoute("/api/no-handlers")({ server: { middleware: [] } });
notServerRoute.methods({ GET: () => new Response("no") });

export const PartialHandlers = createFileRoute("/api/ignored-entries")({
  server: {
    handlers: ({ createHandlers }) => {
      const note = 1;
      void note;
      return createHandlers(dynamicHandlers);
    },
  },
});

export const FilteredEntries = createFileRoute("/api/filtered-entries")({
  server: {
    handlers: {
      ...baseHandlers,
      [dynamicKey]: () => new Response("dyn"),
      CUSTOM: () => new Response("custom"),
    },
  },
});

export function shadowWithBindings(arg: unknown, ...rest: unknown[]) {
  void arg;
  void rest;
  function createFileRoute(_path: string) {
    return (_opts: unknown) => null;
  }
  class Inner {}
  const Expr = class NamedExpr {};
  void Inner;
  void Expr;
  {
    var hoisted = 1;
    void hoisted;
    const nested = createFileRoute("/api/fn-shadow")({
      server: { handlers: { GET: () => null } },
    });
    void nested;
  }
  try {
    throw new Error("x");
  } catch (err) {
    void err;
  }
  void createServerFileRoute;
}
