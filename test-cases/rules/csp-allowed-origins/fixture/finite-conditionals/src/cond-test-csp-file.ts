declare const runtimePart: string;
declare function hasPolicy(parts: string[]): boolean;

export const policyWithDynamicTest = hasPolicy(["connect-src 'self'", runtimePart])
  ? "connect-src 'self' https://a.example https://b.example"
  : "connect-src 'self' https://a.example https://b.example https://c.example";
