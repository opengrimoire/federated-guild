CREATE TABLE IF NOT EXISTS groups (
    id BLOB PRIMARY KEY,
    charter BLOB NOT NULL
) STRICT;

CREATE TABLE IF NOT EXISTS lists (
    id BLOB PRIMARY KEY,
    group_id BLOB NOT NULL REFERENCES groups (id),
    version INTEGER NOT NULL,
    document BLOB NOT NULL,
    UNIQUE (group_id, version)
) STRICT;

-- The members of each list, to find quickly who can see a study.
CREATE TABLE IF NOT EXISTS list_members (
    list_id BLOB NOT NULL REFERENCES lists (id),
    identity BLOB NOT NULL,
    PRIMARY KEY (list_id, identity)
) STRICT, WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS invitations (
    id BLOB PRIMARY KEY,
    group_id BLOB NOT NULL REFERENCES groups (id),
    -- The answer of the organization.
    request BLOB
) STRICT;
CREATE INDEX IF NOT EXISTS invitations_of_group ON invitations (group_id);

CREATE TABLE IF NOT EXISTS studies (
    number INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    group_id BLOB NOT NULL REFERENCES groups (id),
    list_id BLOB NOT NULL REFERENCES lists (id),
    proposal BLOB NOT NULL,
    roster BLOB,
    -- A state of lifecycle.rs as JSON.
    state TEXT NOT NULL,
    is_over INTEGER NOT NULL DEFAULT 0,
    -- When the server must look at it again without a message.
    due INTEGER
) STRICT;
CREATE INDEX IF NOT EXISTS studies_of_group ON studies (group_id);
CREATE INDEX IF NOT EXISTS studies_due ON studies (due) WHERE due IS NOT NULL;

CREATE TABLE IF NOT EXISTS approvals (
    study BLOB NOT NULL REFERENCES studies (id),
    identity BLOB NOT NULL,
    document BLOB NOT NULL,
    PRIMARY KEY (study, identity)
) STRICT;

CREATE TABLE IF NOT EXISTS messages (
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    kind INTEGER NOT NULL,
    position INTEGER NOT NULL,
    body BLOB NOT NULL,
    PRIMARY KEY (study, sum, kind, position)
) STRICT;

CREATE TABLE IF NOT EXISTS totals (
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    assumed_lost INTEGER NOT NULL,
    opening BLOB NOT NULL,
    basis BLOB NOT NULL,
    -- Only for the counts, because the server needs them to continue.
    counts BLOB,
    PRIMARY KEY (study, sum)
) STRICT;

-- Members that have their result, or know that there is none.
CREATE TABLE IF NOT EXISTS finished (
    study BLOB NOT NULL REFERENCES studies (id),
    identity BLOB NOT NULL,
    PRIMARY KEY (study, identity)
) STRICT, WITHOUT ROWID;
