export const loadThenNamed = () => import('../price').then(({ price }) => price(1));
