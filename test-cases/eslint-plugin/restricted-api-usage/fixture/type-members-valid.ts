const LIMITER_KEY = "search";
declare const LIMITER_SYMBOL: unique symbol;

export type Env = {
  RATE_LIMITER?: string;
  [LIMITER_KEY]: string;
  [LIMITER_SYMBOL]: string;
  [LIMITER_index: string]: unknown;
  (LIMITER_argument: string): void;
  new (LIMITER_argument: string): Env;
};

export interface Flags {
  search: "LIMITER_SEARCH";
  [Symbol.iterator](): Iterator<string>;
}

export type Mapped<T> = { [LIMITER_name in keyof T]: T[LIMITER_name] };
export type Names = "LIMITER_A" | "LIMITER_B";
export type Pair = [LIMITER_left: string, LIMITER_right: string];
export enum Kind {
  LIMITER_MEMBER,
}
