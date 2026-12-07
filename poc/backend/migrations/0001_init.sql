CREATE TABLE IF NOT EXISTS messages (
    id         TEXT    PRIMARY KEY NOT NULL,
    content    TEXT    NOT NULL,
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
);

CREATE INDEX IF NOT EXISTS messages_created_at_idx
    ON messages (created_at);
