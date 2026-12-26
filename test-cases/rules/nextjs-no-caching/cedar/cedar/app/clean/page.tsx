// Compare plain fetch options with their TypeScript equivalents.
export default async function Grove() {
  await fetch('/fir', { cache: 'no-store' });
  await fetch?.('/larch', { cache: 'no-store' as const });
  await fetch('/spruce', { cache: 'no-store' } satisfies RequestInit);
  await fetch('/elm', { next: { revalidate: 0 } as const } as const);
  await fetch('/pine', { next: { revalidate: 0 } });
  return null;
}
