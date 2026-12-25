CREATE TABLE IF NOT EXISTS identity (
    number INTEGER PRIMARY KEY CHECK (number = 1),
    -- Encrypted.
    key BLOB NOT NULL,
    -- When a person last made a copy of this file, in seconds since 1970.
    copied INTEGER
) STRICT;

CREATE TABLE IF NOT EXISTS groups (
    id BLOB PRIMARY KEY,
    server TEXT NOT NULL,
    charter BLOB NOT NULL,
    -- Encrypted. Only in the installation of the administrator.
    administrator_key BLOB,
    -- Encrypted. The code to create the group, until the server has it.
    creation BLOB,
    -- The answer to the invitation, until this organization is in the member list.
    join_request BLOB,
    join_sent INTEGER NOT NULL DEFAULT 0,
    -- The newest member list.
    list BLOB,
    -- When the server last answered, in seconds since 1970.
    answered INTEGER
) STRICT;

-- Invitations that wait for an answer, on the side of the administrator.
CREATE TABLE IF NOT EXISTS invitations (
    id BLOB PRIMARY KEY,
    group_id BLOB NOT NULL REFERENCES groups (id),
    -- Encrypted.
    content BLOB NOT NULL,
    sent INTEGER NOT NULL DEFAULT 0
) STRICT;

-- Studies that the administrator of this installation proposed.
CREATE TABLE IF NOT EXISTS proposals (
    id BLOB PRIMARY KEY,
    group_id BLOB NOT NULL REFERENCES groups (id),
    document BLOB NOT NULL,
    size INTEGER NOT NULL,
    sent INTEGER NOT NULL DEFAULT 0,
    withdrawn INTEGER NOT NULL DEFAULT 0,
    -- There is one roster for each proposal. The same bytes go out after a crash.
    roster BLOB
) STRICT;

-- How a person connected a file to the fields of a study, to begin with it the next time.
CREATE TABLE IF NOT EXISTS connections (
    number INTEGER PRIMARY KEY,
    group_id BLOB NOT NULL REFERENCES groups (id),
    -- The identifiers of the fields as JSON, in order.
    fields TEXT NOT NULL,
    -- Encrypted, because it has the names of local columns.
    content BLOB NOT NULL,
    UNIQUE (group_id, fields)
) STRICT;

CREATE TABLE IF NOT EXISTS studies (
    number INTEGER PRIMARY KEY,
    id BLOB NOT NULL UNIQUE,
    group_id BLOB NOT NULL REFERENCES groups (id),
    proposal BLOB NOT NULL,
    list BLOB NOT NULL,
    -- A state of lifecycle.rs as JSON.
    state TEXT NOT NULL,
    approval BLOB,
    -- When this organization approved it, in seconds since 1970.
    approved INTEGER,
    approval_sent INTEGER NOT NULL DEFAULT 0,
    -- Encrypted. The rows and their sources, from the approval until the end.
    snapshot BLOB,
    -- The first roster that arrived, with its approvals. No other one is accepted.
    roster BLOB,
    approvals BLOB,
    -- Encrypted.
    result BLOB,
    -- Whether the server knows that this member has the result.
    finished INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX IF NOT EXISTS studies_of_group ON studies (group_id);

-- The state of this member in each attempt, with the message that goes with it.
CREATE TABLE IF NOT EXISTS attempts (
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    stage INTEGER NOT NULL,
    -- Encrypted.
    state BLOB NOT NULL,
    message BLOB,
    sent INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (study, sum)
) STRICT;

-- The contributors of each total of counts that this member signed or saw.
CREATE TABLE IF NOT EXISTS count_lists (
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    contributors BLOB NOT NULL,
    PRIMARY KEY (study, sum)
) STRICT;

-- The checked total of the counts, which the second sum continues.
CREATE TABLE IF NOT EXISTS counts (
    study BLOB PRIMARY KEY REFERENCES studies (id),
    basis BLOB NOT NULL,
    total BLOB NOT NULL
) STRICT;

-- The numbers that left this computer, written before they leave. Nothing deletes them.
CREATE TABLE IF NOT EXISTS sent (
    number INTEGER PRIMARY KEY,
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    -- In seconds since 1970.
    moment INTEGER NOT NULL,
    -- Encrypted. The content of the study, and the local columns that the numbers come from.
    origin BLOB NOT NULL,
    -- Encrypted. The numbers before their protection, with the selection that says what each one is.
    numbers BLOB NOT NULL,
    UNIQUE (study, sum)
) STRICT;

-- The totals that this member helped to open or saw. Nothing deletes them.
CREATE TABLE IF NOT EXISTS releases (
    number INTEGER PRIMARY KEY,
    study BLOB NOT NULL REFERENCES studies (id),
    sum INTEGER NOT NULL,
    -- Encrypted, because it has the names of local columns.
    release BLOB NOT NULL,
    UNIQUE (study, sum)
) STRICT;
