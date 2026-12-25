export async function register() {
  await import("./tracing");
}

export function onRequestError(error: unknown) {
  console.error(error);
}
