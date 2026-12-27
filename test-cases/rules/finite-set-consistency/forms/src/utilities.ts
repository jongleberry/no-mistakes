export const channels = ["api", "mcp", "web"] as const;
export type Channel = (typeof channels)[number];
export type Picked = Extract<Channel, "api" | "mcp">;
export type Left = Exclude<Channel, "web">;
type All = "api" | "mcp" | "web";
export type Nested = Exclude<Extract<All, All | "extra">, "web">;
