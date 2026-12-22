declare function hasFeature(name: string): boolean;

export const condPolicy = hasFeature("strict")
  ? "connect-src 'self' https://a.example https://b.example"
  : "connect-src 'self' https://a.example https://b.example https://c.example";
