import { write } from "@fixture/store";

function repeat(rows: number[], next: () => unknown) {
  for (const row of rows) {
    if (row) next();
  }
}

function counter() {
  let count = 0;
  return () => {
    count = count + 2;
    return count / 2;
  };
}

function writer() {
  return () => write(1);
}

export function run(rows: number[]) {
  const tick = counter();
  repeat(rows, tick);
  repeat(rows, writer());
}

export function shadow(rows: number[], counter: () => () => number) {
  repeat(rows, counter());
}

function replaced() {
  let index = 0;
  return () => {
    index = index + 1;
    return index;
  };
}
replaced = writer;
export const runChanged = (rows: number[]) => repeat(rows, replaced());

early = writer;
function early() {
  let index = 1;
  return () => {
    index = index + 1;
    return index;
  };
}
export const runEarly = (rows: number[]) => repeat(rows, early());

function readValue() {
  let value = 0;
  return () => {
    value = write(value);
    return value;
  };
}
export const runRead = (rows: number[]) => repeat(rows, readValue());
