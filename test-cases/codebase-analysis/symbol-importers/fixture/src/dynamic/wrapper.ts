declare function register(load: () => Promise<{ price(cents: number): number }>): void;
register(() => import('../price'));
