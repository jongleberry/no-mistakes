// Compare plain fetch options with their TypeScript equivalents.
export default async function Grove() {
  await fetch('/fir', { cache: 'force-cache' });
  await fetch?.('/larch', { cache: 'force-cache' as const });
  await fetch('/spruce', { cache: 'force-cache' } satisfies RequestInit);
  await fetch('/elm', { next: { revalidate: 45 } as const } as const);
  await fetch('/pine', { next: { tags: ['pine'] as const } });
  return null;
}
