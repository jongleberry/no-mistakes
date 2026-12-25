export function checkContract(options: RequestInit, token?: string) {
  fetch("/api/widgets?filter=active", options);
  fetch("/api/widgets?badParam=1", {
    method: "post",
    ...(token && { headers: { authorization: token } }),
  });
  fetch("/api/only-get?orphan=1", options);
}
