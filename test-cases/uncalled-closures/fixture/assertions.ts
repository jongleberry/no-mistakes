import { readFileSync } from "node:fs";

export function lengths() {
  const loaders = [() => readFileSync("data.txt", "utf8")];
  const discarded = [() => 1];
  const ignored = [() => 2];
  const inspected = [() => 3];
  const other = [() => ""];
  (other as typeof discarded);
  void (other as typeof ignored);
  typeof (other as typeof inspected);
  return (other as typeof loaders).length + (other as typeof other).length;
}
