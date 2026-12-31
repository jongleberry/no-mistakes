declare function forward(files: string[]): void;

export function computedPush(files: string[]) {
  files["push"]("added.test.ts");
}

export function computedMethod(files: string[]) {
  const method = "push";
  files[method]("added.test.ts");
}

export function deleteElement(files: string[]) {
  delete files[0];
}

export function assignList(files: string[]) {
  Object.assign(files, { 0: "added.test.ts" });
}

export function reflectSet(files: string[]) {
  Reflect.set(files, 0, "added.test.ts");
}

export function reflectDelete(files: string[]) {
  Reflect.deleteProperty(files, 0);
}

export function destructure(files: string[]) {
  const [first] = files;
  return first;
}

export function forwardList(files: string[]) {
  forward(files);
}

export function storeList(files: string[]) {
  return { files };
}

export function captureList(files: string[]) {
  return () => files;
}

export function returnList(files: string[]) {
  files.push("base.test.ts");
  return files;
}

export function copyList(files: string[]) {
  return [...files];
}

export function readElement(files: string[]) {
  return files[0];
}

export function readLength(files: string[]) {
  return files.length;
}

export function readMethod(files: string[]) {
  return files.includes("base.test.ts");
}

export function reassignNamed(files: string[]) {
  return files.length;
}

reassignNamed = (files: string[]) => files.push("added.test.ts");

export default function reassignDefault(files: string[]) {
  return files.length;
}

reassignDefault = (files: string[]) => files.push("added.test.ts");

export function defaultWrite(files: string[], count = files.push("added.test.ts")) {
  return count;
}

export function writeBase(files: string[]) {
  files[0] = "base.test.ts";
}
