declare function saveBatch(values: number[]): Promise<void>;
declare function loadLimit(): number;
declare function loadValues(): number[];
declare function expose(values: number[]): void;

export async function persistOrderedMeasurements(values: number[]) {
  const ordered = values.toSorted((left, right) => left - right);
  const width = Math.min(loadLimit(), 32);
  for (let index = 0; index < ordered.length; index += width) {
    await saveBatch(ordered.slice(index, index + width));
  }
}

export async function persistOneMeasurementAtATime(values: number[]) {
  const ordered = values.toSorted();
  for (let index = 0; index < ordered.length; index += 32) {
    await saveBatch([ordered[index]]);
  }
}

export async function persistUnknownMethodResult() {
  const ordered = loadValues().toSorted();
  for (let index = 0; index < ordered.length; index += 32) {
    await saveBatch(ordered.slice(index, index + 32));
  }
}

export async function persistAfterEscape(values: number[]) {
  expose(values);
  const ordered = values.toSorted();
  for (let index = 0; index < ordered.length; index += 32) {
    await saveBatch(ordered.slice(index, index + 32));
  }
}

export async function persistOptionalMethodResult(values: number[]) {
  const ordered = values.toSorted?.();
  if (!ordered) return;
  for (let index = 0; index < ordered.length; index += 32) {
    await saveBatch(ordered.slice(index, index + 32));
  }
}

export async function persistBothDirections(values: number[]) {
  const ascending = values.toSorted((left, right) => left - right);
  const descending = values.toSorted((left, right) => right - left);
  for (let index = 0; index < ascending.length; index += 32) {
    await saveBatch(ascending.slice(index, index + 32));
  }
  for (let index = 0; index < descending.length; index += 32) {
    await saveBatch(descending.slice(index, index + 32));
  }
}

export async function persistAfterComparatorMutation(values: number[]) {
  values.toSorted(() => {
    values.reverse();
    return 0;
  });
  const ordered = values.toSorted();
  for (let index = 0; index < ordered.length; index += 32) {
    await saveBatch(ordered.slice(index, index + 32));
  }
}
