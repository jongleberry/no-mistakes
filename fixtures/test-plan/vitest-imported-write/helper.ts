export function extend(files: string[]) {
  files.push("added.test.ts");
}

export const replace = (config: { test: { include: string[] } }) => {
  config.test.include = ["added.test.ts"];
};

export function dynamic(files: string[]) {
  files.push(process.env.EXTRA_TEST!);
}

export function labels(files: string[]) {
  return files.map((file) => file.toUpperCase());
}

export default (test: { include: string[] }) => test.include.push("added.test.ts");

export function opaque(files: string[]) {
  if (process.env.CI) files.push("added.test.ts");
}

export function overwrite(files: string[]) {
  files[0] = "added.test.ts";
}

export function buildAlias(files: string[]) {
  const alias: Record<string, string> = {};
  if (!files.length || !files[0]) return alias;
  for (const file of files) alias[file] = file;
  return alias;
}

export function makePlugins(options: { react: boolean; name: string }) {
  return options.react ? [plugin(options.name)] : [];
}

function plugin(name: string) {
  return { name };
}

export function addTests(_root: string, files: string[]) {
  files.push("added.test.ts");
}

export function escape(files: string[]) {
  return forward(files);
}

declare function forward(files: string[]): void;

export const addAtIndex = function (files: string[]) {
  files[1] = "added.test.ts";
  return true;
};

export function computedIndex(files: string[]) {
  files[Number(process.env.INDEX)] = "added.test.ts";
}

export function conditional(first: string[], second: string[]) {
  (process.env.CI ? first : second).push("added.test.ts");
}

export function replaceList(test: { include: string[] }) {
  test.include = ["added.test.ts"];
}

export function register(options: { name: string }, target: { files: string[] }) {
  target.files.push("added.test.ts");
  return options.name;
}

export function inspect(files: string[], _count: number) {
  return files.length;
}

export function inspectWithLabel(files: string[], label: string) {
  return `${label}:${files.length}`;
}

export function addWithCount(files: string[], _count: unknown) {
  files.push("base.test.ts");
}

export function mapThird(files: string[]) {
  return files.map((file, _i, all) => {
    all.push("added.test.ts");
    return file;
  });
}

export function filterRest(files: string[]) {
  return files.filter((file, ...rest) => {
    (rest[1] as string[]).push("added.test.ts");
    return Boolean(file);
  });
}

export function someArguments(files: string[]) {
  return files.some(function (file) {
    arguments[2].push("added.test.ts");
    return !file;
  });
}

function mutateViaThird(file: string, _i: number, all: string[]) {
  all.push("added.test.ts");
  return !file;
}

export function findNamed(files: string[]) {
  return files.find(mutateViaThird);
}

export function everyThird(files: string[]) {
  return files.every((file, _i, all) => {
    all.push("added.test.ts");
    return Boolean(file);
  });
}

export function flatMapThird(files: string[]) {
  return files.flatMap((file, _i, all) => {
    all.push("added.test.ts");
    return [file];
  });
}

export function mapIndexed(files: string[]) {
  return files.map((file, index) => `${index}:${file}`);
}

export function setAtTwo(files: string[]) {
  files[2] = "added.test.ts";
}

export function setAtOne(files: string[]) {
  files[1] = "base.test.ts";
}

export function inspectPure(
  files: string[],
  _a?: unknown,
  _b?: unknown,
  _c?: unknown,
  _d?: unknown,
  _e?: unknown,
) {
  return files.length;
}
