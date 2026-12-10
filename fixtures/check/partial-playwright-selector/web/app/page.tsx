import { Other } from './other';

export default function Page() {
  // no-mistakes-disable-next-line playwright-unique-test-ids: legacy duplicate
  return <><button data-testid="save">Save</button><Other /></>;
}
