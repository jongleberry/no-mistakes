import { Right } from "./Right";

export function Left() {
  fetch("/api/cycle-left");
  return <Right />;
}
