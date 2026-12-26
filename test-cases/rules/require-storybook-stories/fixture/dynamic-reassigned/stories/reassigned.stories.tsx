export async function loadDynamic(other: { SecondCard: unknown }) {
  let ui = await import("../components");
  ui = await import("../components");
  const kept = await import("../components");
  import("../components").then((mod) => {
    mod = other as typeof mod;
    return mod.SecondCard;
  });
  return [ui.FirstCard, kept.KeptCard];
}
