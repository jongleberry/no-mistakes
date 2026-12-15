export function checkTimeouts(config: {
  timeout?: number;
  projects?: Array<{ timeout?: number }>;
}) {
  if ((config.timeout ?? 0) > 60_000) {
    throw new Error('timeout too high');
  }
  if (Array.isArray(config.projects)) {
    for (const project of config.projects ?? []) {
      if ((project.timeout ?? 0) > 60_000) {
        throw new Error('project timeout too high');
      }
    }
  }
  if (Object.hasOwn(config, 'timeout')) {
    Object.keys(config);
  }
  return config;
}

export const checkDestructured = ({
  timeout = 30_000,
  projects = [],
}: {
  timeout?: number;
  projects?: Array<{ timeout?: number }>;
}) => {
  if (timeout > 60_000) throw new Error('timeout too high');
  if (Array.isArray(projects)) {
    for (const p of projects) {
      if ((p.timeout ?? 0) > 60_000) throw new Error('project timeout too high');
    }
  }
};

export const checkFnExpr = function (config: { timeout?: number }) {
  return config;
};

function localValidator(config: { timeout?: number }) {
  return config;
}
export { localValidator as aliasedValidator };

export default function defaultValidator(config: { timeout?: number }) {
  return config;
}

export function mutateInLoop(config: { projects?: Array<{ testDir?: string }> }) {
  for (const project of config.projects ?? []) {
    project.testDir = 'mutated';
  }
}

let leaked: unknown;
export function leakConfig(config: unknown) {
  leaked = config;
}

export function useArguments() {
  // @ts-expect-error synthetic runtime arguments mutation
  arguments[0].projects = [];
}

export function writeNested(list: Array<{ timeout?: number }>) {
  list[0].timeout = 1;
}

export function validateWithLimit(
  config: { timeout?: number; testDir?: string },
  limit: number,
) {
  if ((config.timeout ?? 0) > limit) {
    throw new Error('timeout too high');
  }
  return config;
}

export function normalizeFallback(
  config: { projects?: Array<{ testDir?: string }> },
  overrideProjects?: Array<{ testDir?: string }>,
) {
  for (const project of overrideProjects ?? config.projects ?? []) {
    project.testDir = './mobile';
  }
}

export function leakInObject(config: unknown) {
  leaked = { config };
}

export function leakBoxed(config: unknown) {
  const box = { config };
  leaked = box;
}

export function leakInArray(config: unknown) {
  leaked = [config];
}

export function mutateThroughBox(config: { testDir?: string }) {
  const box = { config, other: { testDir: './safe' } };
  box.other.testDir = './ignored';
  box.config.testDir = './mobile';
}

export function redirectPredeclaredLoop(projects: Array<{ testDir?: string }>) {
  let project: { testDir?: string };
  for (project of projects) {
    project.testDir = './smoke';
  }
}

export function checkPredeclaredLoop(projects: Array<{ timeout?: number }>) {
  let project: { timeout?: number };
  for (project of projects) {
    if ((project.timeout ?? 0) > 60_000) {
      throw new Error('timeout too high');
    }
  }
}

function renameViaArguments() {
  (arguments[0] as { testDir?: string }).testDir = './other';
  return true;
}

export function mutateViaCallbackArguments(config: { projects: Array<{ testDir?: string }> }) {
  const entries = [config.projects[0]];
  entries.some(renameViaArguments);
}

export async function asyncIdentity<T>(config: T): Promise<T> {
  return config;
}

export function mutateObjectValues(config: { projects: Array<{ testDir?: string }> }) {
  Object.values(config.projects)[0].testDir = './other';
}

export function mutateDeepBox(config: { projects?: Array<{ testDir?: string }> }) {
  const a = { k: config };
  const b = { k: a };
  const c = { k: b };
  c.k.k.k.projects = [];
  c.k.k.k = { projects: [] };
}
