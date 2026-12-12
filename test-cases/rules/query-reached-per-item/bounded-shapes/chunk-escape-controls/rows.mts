export async function readRows(values: (string | null | undefined)[]): Promise<number> {
  return values.length;
}
