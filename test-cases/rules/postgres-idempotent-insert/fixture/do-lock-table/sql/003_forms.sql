DO $$
BEGIN
  LOCK TABLE foo;
  LOCK foo IN EXCLUSIVE MODE;
  LOCK TABLE ONLY foo IN SHARE MODE;
  LOCK TABLE foo, bar IN SHARE MODE NOWAIT;
  LOCK TABLE ONLY foo, ONLY bar NOWAIT;
  LOCK TABLE public.foo *, "bar" IN ACCESS SHARE MODE;
  lock table foo in row share mode nowait;
END $$;
