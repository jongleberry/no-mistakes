export const LIMITS = { pageSize: 30, nested: { max: 50 } };

export function readLimit(input: { pageSize: number }): number {
  return input.pageSize;
}
