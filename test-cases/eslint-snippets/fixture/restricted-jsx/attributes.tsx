const JSON_LD = "application/ld+json";

export function AttributeViolations({ props }: { props: Record<string, unknown> }) {
  return (
    <>
      <script type="application/ld+json">{}</script>
      <script type={"application/ld+json"}>{}</script>
      <script type={`application/ld+json`}>{}</script>
      <script type={"application/ld+json" as const}>{}</script>
      <script type="text/plain" type="application/ld+json">{}</script>
      <script {...props} type="application/ld+json">{}</script>
      <script async />
      <script async={true} />
      <div tabIndex={-1} />
      <div data-mode={null} />
      <svg:path />
    </>
  );
}

export function AttributeCleanTwins({
  mime,
  kind,
  props,
}: {
  mime: string;
  kind: string;
  props: Record<string, unknown>;
}) {
  return (
    <>
      <script type="text/plain">{}</script>
      <script type={"text/plain"}>{}</script>
      <script type={`application/${kind}`}>{}</script>
      <script type={mime}>{}</script>
      <script type={JSON_LD}>{}</script>
      <script type="application/ld+json" type="text/plain">{}</script>
      <script type="application/ld+json" {...props}>{}</script>
      <script async={false} />
      <script src="/app.js" />
      <div tabIndex={0} />
      <div tabIndex={+1} />
      <div data-mode="null" />
      <div data-mode={1n as unknown as string} />
      <svg:rect />
    </>
  );
}
