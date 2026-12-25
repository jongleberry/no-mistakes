import { Left } from "./Left";

export function Right() {
  fetch("/api/cycle-right");
  return <Left />;
}
