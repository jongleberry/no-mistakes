export const sourceAliases = (patterns: string[]) =>
  Object.fromEntries(patterns.map((pattern) => [`@${pattern.split('/')[0]}`, pattern]))
