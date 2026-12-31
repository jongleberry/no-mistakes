type Project = { test: { include: string[] } };
type Item = Project | string[];

function change(item: Item) {
  const files = Array.isArray(item) ? item : item.test.include;
  files.push("added.test.ts");
  return true;
}

export function useElement(items: Item[]) {
  change(items[0]);
}

export function useIterate(items: Item[]) {
  for (const item of items) change(item);
}

export function useSpread(items: Item[]) {
  change([...items][0]);
}

export function useConcat(items: Item[]) {
  change(items.concat()[0]);
}

export function useSlice(items: Item[]) {
  change(items.slice()[0]);
}

export function useToSorted(items: Item[]) {
  change(items.toSorted()[0]);
}

export function useEvery(items: Item[]) {
  items.every((item) => change(item));
}

export function useFilter(items: Item[]) {
  items.filter((item) => change(item));
}

export function useFind(items: Item[]) {
  items.find((item) => change(item));
}

export function useFlatMap(items: Item[]) {
  items.flatMap((item) => change(item));
}

export function useMap(items: Item[]) {
  items.map((item) => change(item));
}

export function useSome(items: Item[]) {
  items.some((item) => change(item));
}

export function useReturned<T extends Item>(items: T[]) {
  return items[0];
}

export function useIncludes(items: Item[]) {
  return items.includes([]);
}

export function useIndexOf(items: Item[]) {
  return items.indexOf([]);
}

export function useJoin(items: Item[]) {
  return items.join();
}

export function useLength(items: Item[]) {
  return items.length;
}

export function* generate(files: string[]) {
  files[0] = "added.test.ts";
}

export const expression = function* (files: string[]) {
  files[0] = "added.test.ts";
};

function* local(files: string[]) {
  files[0] = "added.test.ts";
}

export { local };

export function objectField(options: { files: string[] }) {
  return options.files;
}

export function destructured([files]: string[][]) {
  files.push("added.test.ts");
}

export function inspectMixed(items: unknown[]) {
  return items.slice();
}

export function readTag(options: { tag: unknown }) {
  return options.tag;
}
