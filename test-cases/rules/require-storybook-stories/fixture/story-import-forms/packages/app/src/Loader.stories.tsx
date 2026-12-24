// `Loaded.story.tsx` is outside the `stories` globs and is followed from here.
export const Loader = async () => {
  const loaded = await import("./Loaded.story");
  return <loaded.Shown />;
};
