export function makeAdapter() {
  return {
    length: 1000,
    slice(start: number, _end: number) {
      return [start];
    },
  };
}

export const importedAdapter = makeAdapter();
