DO $guard$
BEGIN
  CREATE TYPE mist AS ENUM ('haze', $t$fog$t$);
  CREATE TYPE rain AS ENUM ('haze', {{rain_label}});
END
$guard$;
CREATE TYPE cloud AS ENUM ('haze', 'fog');
CREATE TYPE wind AS ENUM ('haze');
DROP TYPE wind;
CREATE TYPE wind AS ENUM ('fog');
CREATE TYPE snow AS ENUM ('haze', fog);
