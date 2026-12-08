import { formatCurrency } from '../../../shared/format';

export function formatTotal(items: number[]): string {
  const sum = items.reduce((acc, item) => acc + item, 0);
  return formatCurrency(sum);
}
