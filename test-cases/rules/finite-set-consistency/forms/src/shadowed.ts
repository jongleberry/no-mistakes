type Extract<A, B> = B;
type Exclude<A, B> = A;
export type CustomPick = Extract<"api", "mcp">;
export type CustomLeft = Exclude<"api", "api">;
