import { assertNever } from "./ids";

function kindId(kind: "a" | "b") {
  if (kind === "a") return "kind-a";
  if (kind === "b") return "kind-b";
  return assertNever(kind);
}

export function Kind({ kind }: { kind: "a" | "b" }) {
  const id = kindId(kind);
  return <div data-testid={id} />;
}
