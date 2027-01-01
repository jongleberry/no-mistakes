declare function read(...args: unknown[]): Promise<unknown>;
declare const sources: boolean[];
declare const everything: string;
export async function query(ids: string[]) {
  for (let i = 0; i < ids.length; i += 500) {
    const chunk = ids.slice(i, i + 500);
    await read(chunk.map(id => {
      for (const s of sources) {
        if (s) { id = everything; continue; }
      }
      return id;
    }));
  }
}
