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
