export async function notify(url: string) {
  await fetch(url);
}

export const parse = (response: Response) => response.json();

export function wrap(pending: Promise<Response>) {
  return { pending };
}
