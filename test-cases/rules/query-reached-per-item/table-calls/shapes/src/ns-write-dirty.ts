type Run = (id: string) => unknown;

export const staticWrite: Record<string, Run> = { trim: (id) => id.trim() };
export const assigned: Record<string, Run> = { trim: (id) => id.trim() };
export const reflected: Record<string, Run> = { trim: (id) => id.trim() };
export const defined: Record<string, Run> = { trim: (id) => id.trim() };
export const definedMany: Record<string, Run> = { trim: (id) => id.trim() };
