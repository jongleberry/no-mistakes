declare module "msw/node" {
  export function setupServer(): void;
}

declare namespace JSX {
  interface IntrinsicElements {
    button: Record<string, unknown>;
  }
}
