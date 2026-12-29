export async function load() {
  require("./read");
  await import("./read");
}
