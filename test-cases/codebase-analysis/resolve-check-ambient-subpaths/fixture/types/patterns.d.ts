declare module "*.gql" {
  const query: string;
  export default query;
}
declare module "canvas-kit/shorthand";
declare module "canvas-kit/unrelated" {
  export const unrelated: boolean;
}
declare module "canvas-kit/a*b*c" {
  export const invalidWildcard: boolean;
}
