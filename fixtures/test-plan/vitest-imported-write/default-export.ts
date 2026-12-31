function buildAlias(files: string[]) {
  const alias: Record<string, string> = {};
  for (const file of files) alias[file] = file;
  return alias;
}

export default buildAlias;
