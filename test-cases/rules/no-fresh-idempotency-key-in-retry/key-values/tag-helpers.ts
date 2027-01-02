export function restTag(parts: TemplateStringsArray, ...values: string[]) {
  return `${parts[0]}${values[0]}`;
}

export function reduceTag(parts: TemplateStringsArray, ...values: string[]) {
  return parts.reduce((acc, p, i) => acc + p + (values[i] ?? ""), "");
}

export function rawTag(parts: TemplateStringsArray, ...values: string[]) {
  return String.raw(parts, ...values);
}

export function destructTag(parts: TemplateStringsArray, ...[first]: string[]) {
  return `${parts[0]}${first}`;
}

export function posRestTag(
  parts: TemplateStringsArray,
  first: string,
  ...rest: string[]
) {
  return `${parts[0]}${first}${rest[0]}`;
}

export function posRestReduceTag(
  parts: TemplateStringsArray,
  first: string,
  ...rest: string[]
) {
  return `${parts[0]}${first}${rest.reduce((acc, v) => acc + v, "")}`;
}

export function argsTag(parts: TemplateStringsArray) {
  return `${parts[0]}${arguments[1]}`;
}

export function argsReduceTag(parts: TemplateStringsArray) {
  const args = arguments;
  return parts.reduce((acc, p, i) => acc + p + (args[i + 1] ?? ""), "");
}

export function discardTag(parts: TemplateStringsArray, ..._values: string[]) {
  return `${parts[0]}-fixed`;
}
