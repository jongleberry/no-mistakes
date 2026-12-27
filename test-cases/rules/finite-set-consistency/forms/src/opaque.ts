import type { Channel } from "./utilities";

export type Imported = Exclude<Channel, "web">;
export type Broad = Extract<"api", string>;
export type Partial = Extract<"api" | "mcp", "api" | Channel>;

const widened = ["api", "web"];
const dynamic = ["api", ...widened] as const;
export type Widened = Extract<(typeof widened)[number], "api">;
export type Spread = Exclude<(typeof dynamic)[number], "web">;
const annotated: readonly string[] = ["api", "web"] as const;
export type Annotated = Extract<(typeof annotated)[number], "api">;
