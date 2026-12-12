export async function enqueueParcel(parcel: string[]): Promise<number> {
  return parcel.length;
}

export async function local(items: string[][]) {
  for (const item of items) await enqueueParcel(item);
}
