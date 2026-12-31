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
