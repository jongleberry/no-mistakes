import { enqueueParcel } from 'parcel-api';

export function publish(items: string[]) {
  for (const item of items) enqueueParcel(item);
}
