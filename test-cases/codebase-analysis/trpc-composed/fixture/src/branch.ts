export const orchard = router({
  list: procedure.query(() => []),
  plant: procedure.mutation(() => true),
  watch: procedure.subscription(() => null),
  hidden: procedure.query(() => false),
});
export const other = router({ missing: procedure.query(() => false) });
