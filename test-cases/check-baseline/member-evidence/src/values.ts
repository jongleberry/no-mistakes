export const sql = "SELECT 1";
export const opaque = build();
export function build() { return process.env.SQL; }
