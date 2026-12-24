import { CycleB } from "@/CycleB";

export function CycleA() {
  fetch("/api/cycle-a");
  return <CycleB />;
}
