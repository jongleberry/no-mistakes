export function checkContract(options: RequestInit) {
  fetch("/api/widgets?filter=active", options);
  fetch("/api/widgets?badParam=1", { method: "post" });
}
