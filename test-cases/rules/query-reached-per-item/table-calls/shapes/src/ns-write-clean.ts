type Run = (id: string) => unknown;

export const handlers: Record<string, Run> & { timeout?: number; retries?: number } = {
  trim: (id) => id.trim(),
};
export const meta: Record<string, Run> & {
  retries?: number;
  depth?: number;
  mode?: string;
  note?: string;
} = {
  trim: (id) => id.trim(),
};
