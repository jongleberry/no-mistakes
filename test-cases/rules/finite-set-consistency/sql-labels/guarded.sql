DO LANGUAGE plpgsql $d$
BEGIN
  RAISE NOTICE $notice$CREATE TYPE "Sky" AS ENUM ('ghost')$notice$;
  CREATE TABLE weather (id int);
  CREATE TYPE "air"."Sky" AS ENUM ('it''s', $q$mist--blue$q$);
  CREATE TYPE empty_sky AS ENUM ();
  CREATE TYPE broken_sky AS ENUM ('blue' || 'grey');
END
$d$;
