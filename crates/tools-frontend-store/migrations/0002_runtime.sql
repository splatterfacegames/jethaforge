ALTER TABLE receipts RENAME TO receipts_before_runtime;
CREATE TABLE receipts (
 namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
 catalog_revision TEXT NOT NULL, kind TEXT NOT NULL, descriptor TEXT NOT NULL, semantic_identity BLOB NOT NULL,
 input_revision TEXT, output_revision TEXT, sequence BLOB CHECK(sequence IS NULL OR length(sequence)=8),
 event_cursor BLOB CHECK(event_cursor IS NULL OR length(event_cursor)=8),
 status TEXT NOT NULL CHECK(status IN ('accepted','succeeded','rejected')), result BLOB NOT NULL,
 error_code TEXT, error_detail TEXT, PRIMARY KEY(namespace,actor,resource,operation_id)
);
INSERT INTO receipts SELECT * FROM receipts_before_runtime;
DROP TABLE receipts_before_runtime;
CREATE TABLE jobs (
 namespace TEXT NOT NULL, job_id TEXT NOT NULL, initial_attempt_id TEXT NOT NULL, current_attempt_id TEXT NOT NULL,
 generation BLOB NOT NULL CHECK(length(generation)=8), sequence BLOB NOT NULL CHECK(length(sequence)=8),
 cancel_requested INTEGER NOT NULL CHECK(cancel_requested IN (0,1)),
 executor_id TEXT NOT NULL, executor_version TEXT NOT NULL, bundle_sha256 TEXT NOT NULL,
 catalog_revision TEXT NOT NULL, kind TEXT NOT NULL, input_descriptor TEXT NOT NULL, result_descriptor TEXT NOT NULL,
 parameters BLOB NOT NULL, fingerprint BLOB NOT NULL,
 wall_time_ms BLOB NOT NULL CHECK(length(wall_time_ms)=8), memory_bytes BLOB NOT NULL CHECK(length(memory_bytes)=8),
 scratch_bytes BLOB NOT NULL CHECK(length(scratch_bytes)=8), output_bytes BLOB NOT NULL CHECK(length(output_bytes)=8),
 output_count INTEGER NOT NULL, max_processes INTEGER NOT NULL, PRIMARY KEY(namespace,job_id)
);
CREATE TABLE job_inputs (
 namespace TEXT NOT NULL, job_id TEXT NOT NULL, position INTEGER NOT NULL,
 source_namespace TEXT NOT NULL, resource TEXT NOT NULL, revision TEXT NOT NULL, sha256 TEXT NOT NULL,
 PRIMARY KEY(namespace,job_id,position), FOREIGN KEY(namespace,job_id) REFERENCES jobs(namespace,job_id)
);
CREATE TABLE job_artifacts (
 namespace TEXT NOT NULL, job_id TEXT NOT NULL, position INTEGER NOT NULL, artifact_namespace TEXT NOT NULL,
 artifact_id TEXT NOT NULL, sha256 TEXT NOT NULL, byte_count BLOB NOT NULL CHECK(length(byte_count)=8),
 PRIMARY KEY(namespace,job_id,position), FOREIGN KEY(namespace,job_id) REFERENCES jobs(namespace,job_id)
);
CREATE TABLE job_attempts (
 namespace TEXT NOT NULL, job_id TEXT NOT NULL, attempt_id TEXT NOT NULL,
 generation BLOB NOT NULL CHECK(length(generation)=8), controller_epoch BLOB NOT NULL CHECK(length(controller_epoch)=8),
 launch_id TEXT NOT NULL, predecessor TEXT,
 observation TEXT NOT NULL CHECK(observation IN ('queued','starting','running','cancelling','unreachable','terminal')),
 outcome TEXT CHECK(outcome IN ('succeeded','failed','cancelled','timed_out','refused')),
 cleanup INTEGER NOT NULL CHECK(cleanup IN (0,1)), process_identity BLOB, candidate BLOB,
 candidate_sequence BLOB CHECK(candidate_sequence IS NULL OR length(candidate_sequence)=8), result BLOB, diagnostic BLOB,
 evidence_identity BLOB, evidence_exit_code INTEGER, evidence_empty INTEGER,
 evidence_reason TEXT, evidence_time BLOB CHECK(evidence_time IS NULL OR length(evidence_time)=8),
 PRIMARY KEY(namespace,attempt_id), UNIQUE(namespace,job_id,generation), UNIQUE(namespace,launch_id),
 FOREIGN KEY(namespace,job_id) REFERENCES jobs(namespace,job_id),
 CHECK((observation='terminal')=(outcome IS NOT NULL))
);
CREATE TABLE job_outbox (
 namespace TEXT NOT NULL, launch_id TEXT NOT NULL, attempt_id TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('pending','claimed','finished')),
 controller_epoch BLOB NOT NULL CHECK(length(controller_epoch)=8),
 PRIMARY KEY(namespace,launch_id), UNIQUE(namespace,attempt_id),
 FOREIGN KEY(namespace,attempt_id) REFERENCES job_attempts(namespace,attempt_id)
);
CREATE TABLE job_events (
 cursor BLOB PRIMARY KEY NOT NULL CHECK(length(cursor)=8), namespace TEXT NOT NULL, job_id TEXT NOT NULL,
 sequence BLOB NOT NULL CHECK(length(sequence)=8), attempt_id TEXT NOT NULL, kind TEXT NOT NULL,
 FOREIGN KEY(namespace,job_id) REFERENCES jobs(namespace,job_id)
);
CREATE TABLE runtime_hosts (
 namespace TEXT PRIMARY KEY NOT NULL, epoch BLOB NOT NULL CHECK(length(epoch)=8), owner_id TEXT NOT NULL
);
CREATE TABLE job_control_receipts (
 namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
 disposition TEXT NOT NULL CHECK(disposition IN ('requested','already_terminal','too_late','rejected')),
 PRIMARY KEY(namespace,actor,resource,operation_id),
 FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES receipts(namespace,actor,resource,operation_id)
);
