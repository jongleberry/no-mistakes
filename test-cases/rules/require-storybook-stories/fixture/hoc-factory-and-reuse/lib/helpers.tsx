export function describeCard(view: unknown) {
  return { view };
}

export function makeBanner() {
  return function BannerView() {
    return <section />;
  };
}
