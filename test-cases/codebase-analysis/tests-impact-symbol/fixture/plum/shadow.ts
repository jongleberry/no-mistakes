import { Plum } from "./fruit";

function pack<Plum>(value: Plum) {
  const box: { value: Plum } = { value };
  return box;
}
