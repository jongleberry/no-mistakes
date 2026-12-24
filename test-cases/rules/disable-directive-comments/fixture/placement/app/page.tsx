export function Page() {
  return (
    <div>
      <i id="name" />
      {/* no-mistakes-disable-next-line playwright-unique-html-ids: only one is shown */}
      <b id="name" />
      {/* no-mistakes-disable-next-line playwright-unique-html-ids: no longer needed */}
      <b id="other" />
      // no-mistakes-disable-next-line playwright-unique-html-ids: JSX text still counts
      <u id="name" />
    </div>
  );
}
