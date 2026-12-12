import { enqueueParcel } from 'parcel-api';

export function publish(groups: string[][]) {
  for (const group of groups) enqueueParcel(group);
}
