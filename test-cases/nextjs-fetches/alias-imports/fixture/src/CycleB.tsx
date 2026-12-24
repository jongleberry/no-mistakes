import { CycleA } from "@/CycleA";

export function CycleB() {
  fetch("/api/cycle-b");
  return <CycleA />;
}
