export const loadThenTax = () => import('../price').then((m) => m.tax(1));
