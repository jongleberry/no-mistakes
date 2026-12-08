import { badgeText } from '../src/badge';

export function Badge() {
  return <span data-testid="badge">{badgeText()}</span>;
}
