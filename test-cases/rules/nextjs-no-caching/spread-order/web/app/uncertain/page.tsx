// Unknown later spreads can change cache or next settings and must be unanalyzable.
declare const unknownInit: RequestInit;
declare const unknownNext: NonNullable<RequestInit['next']>;

const extra = { ...unknownInit };
const uncertainInit = { cache: 'force-cache', ...unknownInit };
const clean = { cache: 'no-store' };

export default async function Uncertain() {
  await fetch('/a', { cache: 'force-cache', ...unknownInit });
  await fetch('/a-typed', { cache: 'force-cache', ...unknownInit } satisfies RequestInit);
  await fetch('/b', { cache: 'no-store', ...unknownInit });
  await fetch('/c', { next: { revalidate: 60 }, ...unknownInit });
  await fetch('/d', { next: { revalidate: 0 }, ...unknownInit });
  await fetch('/e', { next: { revalidate: 60, ...unknownNext } });
  await fetch('/f', { next: { revalidate: 0, ...unknownNext } });
  await fetch('/g', { next: { tags: ['a'], ...unknownNext } });
  await fetch('/h', { next: { revalidate: 60, tags: ['a'], ...unknownNext, revalidate: 0 } });
  await fetch('/i', { cache: 'force-cache', ...extra });
  await fetch('/j', uncertainInit);
  return null;
}

export async function Shadowed(clean: RequestInit) {
  await fetch('/k', { cache: 'force-cache', ...clean });
  return null;
}
