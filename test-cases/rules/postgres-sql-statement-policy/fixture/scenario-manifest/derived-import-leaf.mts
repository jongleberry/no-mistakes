export const SCALES = ["small", "large"] as const;
export const SOURCES = [
  { name: "feed", pages: 2, published: true, live: true },
  { name: "archive", pages: 3, published: true, live: false },
  { name: "draft", pages: 1, published: false, live: false },
] as const;
