-- CREATE TYPE quoted AS ENUM ('commented');
CREATE TYPE "quoted" AS ENUM ('open', 'closed', 'archived');
CREATE TYPE public.qualified AS ENUM ('open', 'closed', 'archived');
CREATE TYPE "public" . "Both" AS ENUM ('open', 'closed', 'archived');
CREATE TYPE audit.shared AS ENUM ('read');
CREATE TYPE billing.shared AS ENUM ('open', 'closed', 'archived');
CREATE TYPE audit.preferred AS ENUM ('read');
CREATE TYPE preferred AS ENUM ('open', 'closed', 'archived');
DO $$ BEGIN
  CREATE TYPE guarded AS ENUM ('open', 'closed', 'archived');
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;
