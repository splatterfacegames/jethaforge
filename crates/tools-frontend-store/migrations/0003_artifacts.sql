CREATE TABLE artifacts (
 namespace TEXT NOT NULL, artifact_id TEXT NOT NULL, sha256 TEXT NOT NULL,
 byte_count BLOB NOT NULL CHECK(length(byte_count)=8), original_name TEXT,
 declared_media_type TEXT NOT NULL, verified_media_type TEXT, producer_attempt TEXT,
 kind TEXT, descriptor TEXT, partial INTEGER NOT NULL CHECK(partial IN (0,1)), origin_upload_id TEXT,
 PRIMARY KEY(namespace,artifact_id),
 FOREIGN KEY(namespace,producer_attempt) REFERENCES job_attempts(namespace,attempt_id)
);
CREATE TABLE artifact_sources (
 namespace TEXT NOT NULL, artifact_id TEXT NOT NULL, position INTEGER NOT NULL CHECK(position>=0 AND position<1024),
 source_namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL, sha256 TEXT NOT NULL,
 PRIMARY KEY(namespace,artifact_id,position),
 FOREIGN KEY(namespace,artifact_id) REFERENCES artifacts(namespace,artifact_id)
);
CREATE TABLE artifact_uploads (
 namespace TEXT NOT NULL, upload_id TEXT NOT NULL, actor TEXT NOT NULL,
 declared_bytes BLOB NOT NULL CHECK(length(declared_bytes)=8), maximum_bytes BLOB NOT NULL CHECK(length(maximum_bytes)=8),
 admitted_maximum BLOB NOT NULL CHECK(length(admitted_maximum)=8), chunk_bytes INTEGER NOT NULL CHECK(chunk_bytes>0 AND chunk_bytes<=4194304),
 expected_sha256 TEXT, original_name TEXT NOT NULL, declared_media_type TEXT NOT NULL,
 staging_token TEXT NOT NULL UNIQUE, committed_offset BLOB NOT NULL CHECK(length(committed_offset)=8),
 state TEXT NOT NULL CHECK(state IN ('open','sealing','sealed','aborted')), artifact_id TEXT,
 seal_generation BLOB NOT NULL CHECK(length(seal_generation)=8), failure TEXT,
 PRIMARY KEY(namespace,upload_id),
 CHECK((state='open' AND artifact_id IS NULL) OR (state IN ('sealing','sealed') AND artifact_id IS NOT NULL) OR state='aborted'),
 CHECK((state='aborted')=(failure IS NOT NULL))
);
CREATE TABLE artifact_chunks (
 namespace TEXT NOT NULL, upload_id TEXT NOT NULL, offset BLOB NOT NULL CHECK(length(offset)=8),
 byte_count INTEGER NOT NULL CHECK(byte_count>0 AND byte_count<=4194304), sha256 TEXT NOT NULL,
 PRIMARY KEY(namespace,upload_id,offset),
 FOREIGN KEY(namespace,upload_id) REFERENCES artifact_uploads(namespace,upload_id)
);
CREATE TABLE job_attempt_outputs (
 namespace TEXT NOT NULL, attempt_id TEXT NOT NULL, position INTEGER NOT NULL CHECK(position>=0 AND position<1024),
 artifact_id TEXT NOT NULL, PRIMARY KEY(namespace,attempt_id,position), UNIQUE(namespace,attempt_id,artifact_id),
 FOREIGN KEY(namespace,attempt_id) REFERENCES job_attempts(namespace,attempt_id),
 FOREIGN KEY(namespace,artifact_id) REFERENCES artifacts(namespace,artifact_id)
);
ALTER TABLE job_attempts ADD COLUMN result_catalog_revision TEXT;
ALTER TABLE job_attempts ADD COLUMN result_kind TEXT;
ALTER TABLE job_attempts ADD COLUMN result_descriptor_sha256 TEXT;
ALTER TABLE job_attempts ADD COLUMN result_root TEXT CHECK(
 (result_catalog_revision IS NULL AND result_kind IS NULL AND result_descriptor_sha256 IS NULL AND result_root IS NULL) OR
 (result_catalog_revision IS NOT NULL AND result_kind IS NOT NULL AND result_descriptor_sha256 IS NOT NULL AND result_root IS NOT NULL)
);
