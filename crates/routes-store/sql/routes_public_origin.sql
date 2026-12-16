-- The table of routes-store's public origins. Copy this file unchanged into the service's own migrations directory
-- (for example migrations/0007_routes_public_origin.sql): the service applies it with its own migrator (anchor's
-- `migrate`), so the service owns its migration history. A later change of this table comes with a Migration line in
-- the CHANGELOG: the statements to add in a new migration.
--
-- The name is not schema-qualified: it lands where the migrating role's search_path points, and the service needs the
-- same search_path.
--
-- scope: '' is the whole deployment; an app that has tenants or brands puts their key here.
-- url:   a PublicUrl as written (origin and optional base path), already checked by the routes crate.
-- kind:  'canonical' (the main address; at most one per scope) or 'alias'.
-- status: 'unchecked' until a check ran, then 'ok' or 'failing'; checked_at is the time of the last check.
--
-- Grants are the service's own: SELECT, INSERT, UPDATE and DELETE on routes_public_origin.

CREATE TABLE routes_public_origin (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    scope      text NOT NULL DEFAULT '' CHECK (length(scope) <= 200),
    url        text NOT NULL CHECK (length(url) BETWEEN 1 AND 2000),
    kind       text NOT NULL CHECK (kind IN ('canonical', 'alias')),
    status     text NOT NULL DEFAULT 'unchecked' CHECK (status IN ('unchecked', 'ok', 'failing')),
    checked_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT routes_public_origin_url_per_scope UNIQUE (scope, url)
);

-- One canonical address per scope.
CREATE UNIQUE INDEX routes_public_origin_one_canonical ON routes_public_origin (scope) WHERE kind = 'canonical';
