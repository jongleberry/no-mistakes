type Env = { LIMITER_SEARCH?: string };
interface Other {
  LIMITER_OTHER?: string;
}
export const o = { LIMITER_VALUE: 1 };

export interface Bindings extends Other {
  readonly LIMITER_READONLY: string;
  LIMITER_METHOD(key: string): void;
  LIMITER_OPTIONAL_METHOD?(): void;
  get LIMITER_GETTER(): string;
  set LIMITER_SETTER(value: string);
  "LIMITER_QUOTED": string;
  ["LIMITER_COMPUTED"]: string;
  [`LIMITER_TEMPLATE`]: string;
  nested: { LIMITER_NESTED: string; deeper: { LIMITER_DEEPER?: Env } };
}

export function read(env: { LIMITER_PARAMETER: string }) {
  return env;
}

declare global {
  interface ProcessEnv {
    LIMITER_GLOBAL?: string;
  }
}
