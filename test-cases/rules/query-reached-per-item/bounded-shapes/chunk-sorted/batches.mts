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
