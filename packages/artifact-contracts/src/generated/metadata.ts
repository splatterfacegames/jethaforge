// Generated from BFBS; do not edit.
export const metadata = {
  "catalog": {},
  "descriptor_sha256": "5f4e69547f57d812d262fa04786e8833e9c1d25ab0bd253b3b135d094cee67af",
  "enums": {},
  "generator_version": 1,
  "identifiers": {
    "ArtifactDescriptor": "TFA1",
    "ArtifactPayloadReference": "TFP1",
    "JobView": "TFJ1",
    "WorkerFrame": "TFW1"
  },
  "objects": {
    "ArtifactDescriptor": {
      "attributes": {
        "runtime_catalog": "tools.artifacts/v1",
        "runtime_kind": "artifact.descriptor/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "key",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 3,
            "object": "ArtifactKey"
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "blob",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 6,
            "object": "BlobRef"
          }
        },
        {
          "attributes": {
            "id": "2"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "original_name",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "declared_media_type",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "4"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "verified_media_type",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "5"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "producer_attempt",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "6"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "sources",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 8,
            "object": "RevisionPin"
          }
        },
        {
          "attributes": {
            "id": "7"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 7,
          "name": "kind",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "8"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 8,
          "name": "descriptor",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "9"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 9,
          "name": "partial",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "Bool",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "ArtifactInput": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "key",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 3,
            "object": "ArtifactKey"
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "blob",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 6,
            "object": "BlobRef"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "ArtifactKey": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "namespace",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "artifact_id",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "ArtifactPayloadReference": {
      "attributes": {
        "payload_catalog": "tools.artifact-payloads/v1",
        "payload_kind": "artifact.payload-reference/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "artifact",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 1,
            "object": "ArtifactDescriptor"
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "catalog_revision",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "kind",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "descriptor_sha256",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "4",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "root",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Artifacts.V1"
    },
    "ArtifactRead": {
      "attributes": {
        "runtime_catalog": "tools.artifacts/v1",
        "runtime_kind": "artifact.read/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "key",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 3,
            "object": "ArtifactKey"
          }
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "offset",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "ULong",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "count",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "UInt",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "BeginUpload": {
      "attributes": {
        "runtime_catalog": "tools.artifacts/v1",
        "runtime_kind": "artifact.begin-upload/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "namespace",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "upload_id",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "declared_bytes",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "ULong",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "3"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "maximum_bytes",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "ULong",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "4"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "expected_sha256",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "5",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "original_name",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "6",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "declared_media_type",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "BlobRef": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "sha256",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "byte_count",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "ULong",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "BoundPayload": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "catalog_revision",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "kind",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "descriptor_sha256",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "root",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "4",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "bytes",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "UByte",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "RevisionPin": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "namespace",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "resource",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "revision",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "snapshot_sha256",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "SealUpload": {
      "attributes": {
        "runtime_catalog": "tools.artifacts/v1",
        "runtime_kind": "artifact.seal-upload/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "namespace",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "upload_id",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "artifact_id",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "UploadView": {
      "attributes": {
        "runtime_catalog": "tools.artifacts/v1",
        "runtime_kind": "artifact.upload-view/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "upload_id",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "offset",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "ULong",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        },
        {
          "attributes": {
            "id": "2"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "sealed_artifact_id",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "String",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    }
  },
  "payload_catalog": {
    "tools.artifact-payloads/v1|artifact.payload-reference/v1": {
      "catalog_revision": "tools.artifact-payloads/v1",
      "descriptor_sha256": "5f4e69547f57d812d262fa04786e8833e9c1d25ab0bd253b3b135d094cee67af",
      "input_type": "ToolsFrontend.Artifacts.V1.ArtifactPayloadReference",
      "kind": "artifact.payload-reference/v1",
      "root": "ArtifactPayloadReference"
    }
  }
} as const;
