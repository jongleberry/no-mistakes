function FetchingView() {
  fetch("/jsx-member");
  return null;
}

export function DeferredJsxMemberMiss() {
  const views: Record<string, any> = { Other: FetchingView };
  return <button onClick={() => <views.Missing />}>Open</button>;
}

export function RenderJsxMemberMiss() {
  const views: Record<string, any> = { Other: FetchingView };
  return <views.Missing />;
}
