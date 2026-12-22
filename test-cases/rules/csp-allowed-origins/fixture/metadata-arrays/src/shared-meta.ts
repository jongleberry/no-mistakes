export interface OriginMeta {
  readonly origin: string;
  readonly directives: readonly string[];
}

export const IMPORTED_DIRECTIVE = "connect-src";
export const IMPORTED_DIRECTIVES = ["script-src", "connect-src"] as const;
export const IMPORTED_POLICY = "default-src 'self'; connect-src https://a.example";
export const IMPORTED_STATIC_ORIGINS = ["https://a.example"] as const;
export let IMPORTED_MUTABLE_ORIGINS = ["https://a.example"];

export const IMPORTED_REGISTERED: readonly OriginMeta[] = [
  { origin: "https://a.example", directives: ["script-src", "connect-src"] },
];

export const IMPORTED_FROZEN_REGISTERED = Object.freeze([
  Object.freeze({
    origin: "https://a.example",
    directives: Object.freeze(["script-src", "connect-src"] as const),
  }),
]);
