
            CREATE TABLE IF NOT EXISTS resources (
                namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8),
                PRIMARY KEY(namespace,resource));
            CREATE TABLE IF NOT EXISTS revisions (
                namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8), digest TEXT NOT NULL,
                previous_revision TEXT, operation_id TEXT NOT NULL, actor TEXT NOT NULL,
                PRIMARY KEY(namespace,resource,revision));
            CREATE TABLE IF NOT EXISTS receipts (
                namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
                catalog_revision TEXT NOT NULL, kind TEXT NOT NULL, descriptor TEXT NOT NULL,
                semantic_identity BLOB NOT NULL, input_revision TEXT, output_revision TEXT,
                sequence BLOB CHECK(sequence IS NULL OR length(sequence)=8),
                event_cursor BLOB CHECK(event_cursor IS NULL OR length(event_cursor)=8),
                status TEXT NOT NULL CHECK(status IN ('succeeded','rejected')), result BLOB NOT NULL,
                error_code TEXT, error_detail TEXT,
                PRIMARY KEY(namespace,actor,resource,operation_id));
            CREATE TABLE IF NOT EXISTS events (
                cursor BLOB PRIMARY KEY NOT NULL CHECK(length(cursor)=8), namespace TEXT NOT NULL,
                resource TEXT NOT NULL, actor TEXT NOT NULL, operation_id TEXT NOT NULL,
                previous_revision TEXT, revision TEXT NOT NULL,
                sequence BLOB NOT NULL CHECK(length(sequence)=8));
