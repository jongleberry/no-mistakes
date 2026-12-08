import { billingStatus } from '../services/billing';

export function handleBilling(): string {
  return billingStatus();
}
