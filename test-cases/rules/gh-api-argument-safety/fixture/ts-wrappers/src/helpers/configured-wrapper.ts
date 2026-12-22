declare function externalRun(cmd: string, args: string[]): Promise<unknown>;

export function configuredExec(cmd: string, args: string[]) {
  return externalRun(cmd, args);
}

export function configuredGhApi(args: string[]) {
  return externalRun("gh", ["api", ...args]);
}
