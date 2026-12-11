class SingleItemSlice extends Array<number> {
  override slice(start = 0): number[] {
    return super.slice(start, start + 1);
  }
}

export function customIds(): number[] {
  return new SingleItemSlice(1, 2);
}
