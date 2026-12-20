function inventory(tiles: string[], capacity: number) {
  let anotherBatch = tiles.length >= capacity;
  const full = tiles.length === capacity;
  anotherBatch = capacity <= tiles.length;
  anotherBatch = tiles.length == capacity;
  anotherBatch = tiles.length > capacity;
  anotherBatch = tiles.length >= minimum;
  return { anotherBatch: capacity === tiles.length };
}
