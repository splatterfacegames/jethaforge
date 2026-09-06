CREATE TABLE source_operation_publications (
 namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
 result_catalog_revision TEXT NOT NULL, result_kind TEXT NOT NULL,
 result_descriptor_sha256 TEXT NOT NULL, result_root TEXT NOT NULL,
 PRIMARY KEY(namespace,actor,resource,operation_id),
 FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES receipts(namespace,actor,resource,operation_id)
);
CREATE TABLE source_operation_inputs (
 namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
 position INTEGER NOT NULL CHECK(position>=0 AND position<1024),
 source_namespace TEXT NOT NULL, source_resource TEXT NOT NULL, revision TEXT NOT NULL, sha256 TEXT NOT NULL,
 PRIMARY KEY(namespace,actor,resource,operation_id,position),
 FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES source_operation_publications(namespace,actor,resource,operation_id)
);
CREATE TABLE source_operation_artifacts (
 namespace TEXT NOT NULL, actor TEXT NOT NULL, resource TEXT NOT NULL, operation_id TEXT NOT NULL,
 position INTEGER NOT NULL CHECK(position>=0 AND position<1024), artifact_namespace TEXT NOT NULL, artifact_id TEXT NOT NULL,
 PRIMARY KEY(namespace,actor,resource,operation_id,position),
 UNIQUE(namespace,actor,resource,operation_id,artifact_namespace,artifact_id),
 FOREIGN KEY(namespace,actor,resource,operation_id) REFERENCES source_operation_publications(namespace,actor,resource,operation_id),
 FOREIGN KEY(artifact_namespace,artifact_id) REFERENCES artifacts(namespace,artifact_id)
);
