vi.mock(import("pkg"), () => ({}));
const source = "pkg";
await import(source);
