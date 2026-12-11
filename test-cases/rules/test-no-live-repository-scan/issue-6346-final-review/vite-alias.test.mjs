export const matches = import.meta.glob("assets/migrations/*.sql", {
  base: "./",
  query: "?raw",
  eager: true,
  import: "default",
});
