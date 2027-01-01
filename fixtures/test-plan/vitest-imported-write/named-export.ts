function buildAlias(files: string[]) {
  const alias: Record<string, string> = {};
  for (const file of files) alias[file] = file;
  return alias;
}

function extendNamed(files: string[]) {
  files.push("added.test.ts");
}

export { buildAlias, extendNamed };
