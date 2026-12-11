CREATE TABLE local_images (
    entity TEXT NOT NULL CHECK(entity IN ('goal','trade')),
    card TEXT NOT NULL,
    server TEXT NOT NULL,
    media_id TEXT NOT NULL UNIQUE,
    PRIMARY KEY(entity,card)
) STRICT;
PRAGMA user_version = 10;
