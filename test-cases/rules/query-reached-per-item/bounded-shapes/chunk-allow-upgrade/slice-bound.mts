declare function read(ids: string[]): Promise<void>;

export async function sliceBoundDirect(ids: string[]) {
  for (let i = 0; i < ids.length; i += 100) {
    const chunk = ids.slice(i, i + 100);
    await read(chunk);
  }
}
