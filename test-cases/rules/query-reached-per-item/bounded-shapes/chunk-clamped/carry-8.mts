declare function read(...args: unknown[]): Promise<void>;
const CAP = 32;

export async function carry(ids: string[]) {
  let item0: string | undefined;
  let item1: string | undefined;
  let item2: string | undefined;
  let item3: string | undefined;
  let item4: string | undefined;
  let item5: string | undefined;
  let item6: string | undefined;
  let item7: string | undefined;
  for (let i = 0; i < ids.length; i += CAP) {
    const chunk = ids.slice(i, i + CAP);
    await read(chunk);
    await read(chunk, item7);
    item7 = item6;
    item6 = item5;
    item5 = item4;
    item4 = item3;
    item3 = item2;
    item2 = item1;
    item1 = item0;
    item0 = ids[i];
  }
}
