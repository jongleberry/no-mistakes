export type Yarn = "blue" | "gold";
export interface Shuttle {
  shade: Yarn;
}
export const weave = (tool: Shuttle) => tool.shade;
