// Generated from BFBS; do not edit.
export const metadata = {
  "catalog": {},
  "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
  "enums": {
    "0": {
      "name": "JobCleanup",
      "namespace": "ToolsFrontend.Runtime.V1",
      "values": {
        "Confirmed": 1,
        "Unknown": 0
      }
    },
    "1": {
      "name": "JobDesired",
      "namespace": "ToolsFrontend.Runtime.V1",
      "values": {
        "Active": 0,
        "Cancel": 1
      }
    },
    "2": {
      "name": "JobObservation",
      "namespace": "ToolsFrontend.Runtime.V1",
      "values": {
        "Cancelling": 3,
        "Queued": 0,
        "Running": 2,
        "Starting": 1,
        "Terminal": 5,
        "Unreachable": 4
      }
    },
    "3": {
      "name": "JobOutcome",
      "namespace": "ToolsFrontend.Runtime.V1",
      "values": {
        "Cancelled": 2,
        "Failed": 1,
        "Refused": 4,
        "Succeeded": 0,
        "TimedOut": 3
      }
    }
  },
  "generator_version": 1,
  "identifiers": {
    "ArtifactDescriptor": "TFA1",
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
            "index": 2,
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
            "index": 7,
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
            "index": 17,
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
            "index": 2,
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
            "index": 7,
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
            "index": 2,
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
    "AttemptFence": {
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
          "name": "job_id",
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
          "name": "attempt_id",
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
            "id": "3"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "generation",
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
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "controller_epoch",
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
            "id": "5",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "launch_id",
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
    "AttemptView": {
      "attributes": {
        "runtime_catalog": "tools.jobs/v1",
        "runtime_kind": "job.attempt/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
          }
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "observation",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 2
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
          "name": "outcome",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 3
          }
        },
        {
          "attributes": {
            "id": "3"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "cleanup",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0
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
          "name": "predecessor_attempt_id",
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
          "name": "result",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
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
          "name": "diagnostic",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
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
    "BundleFile": {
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
          "name": "path",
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
            "id": "2"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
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
    "BundleManifest": {
      "attributes": {
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.bundle/v1"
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
          "name": "schema",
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
          "name": "platform",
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
          "name": "python_version",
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
          "name": "files",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 9,
            "object": "BundleFile"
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
          "name": "dependencies",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 24,
            "object": "WorkerDependency"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "CancelJob": {
      "attributes": {
        "runtime_catalog": "tools.jobs/v1",
        "runtime_kind": "job.cancel/v1"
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
          "name": "job_id",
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
          "name": "attempt_id",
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
          "name": "generation",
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
    "ExecutorBinding": {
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
          "name": "executor_id",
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
          "name": "executor_version",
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
          "name": "bundle_sha256",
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
            "id": "4",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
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
            "id": "5",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "input_descriptor",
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
          "name": "result_descriptor",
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
    "JobBudget": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "wall_time_ms",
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
            "id": "1"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "process_memory_bytes",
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
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "scratch_bytes",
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
          "name": "output_bytes",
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
          "name": "output_count",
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
        },
        {
          "attributes": {
            "id": "5"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "max_processes",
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
    "JobProgress": {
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
          "name": "stage_id",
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
          "name": "completed",
          "optional": true,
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
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "total",
          "optional": true,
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "fraction",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "Double",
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
          "name": "message",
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
    },
    "JobView": {
      "attributes": {
        "runtime_catalog": "tools.jobs/v1",
        "runtime_kind": "job.view/v1"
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
          "name": "job_id",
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
            "id": "3"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "sequence",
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
            "id": "4",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "current_attempt_id",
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
            "id": "5"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "generation",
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
            "id": "6"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "desired",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 1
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
          "name": "observation",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 2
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
          "name": "outcome",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 3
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
          "name": "cleanup",
          "optional": false,
          "required": false,
          "type": {
            "base_size": 1,
            "base_type": "UByte",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0
          }
        },
        {
          "attributes": {
            "id": "10"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 10,
          "name": "sources",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 17,
            "object": "RevisionPin"
          }
        },
        {
          "attributes": {
            "id": "11"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 11,
          "name": "artifacts",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 1,
            "object": "ArtifactInput"
          }
        },
        {
          "attributes": {
            "id": "12"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 12,
          "name": "executor",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 12,
            "object": "ExecutorBinding"
          }
        },
        {
          "attributes": {
            "id": "13"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 13,
          "name": "budget",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 13,
            "object": "JobBudget"
          }
        },
        {
          "attributes": {
            "id": "14"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 14,
          "name": "progress",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 14,
            "object": "JobProgress"
          }
        },
        {
          "attributes": {
            "id": "15"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 15,
          "name": "result",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "RetryJob": {
      "attributes": {
        "runtime_catalog": "tools.jobs/v1",
        "runtime_kind": "job.retry/v1"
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
          "name": "job_id",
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
          "name": "prior_attempt_id",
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
          "name": "generation",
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
    "RuntimeEvent": {
      "attributes": {
        "runtime_catalog": "tools.jobs/v1",
        "runtime_kind": "job.event/v1"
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
          "name": "stream",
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
          "name": "cursor",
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
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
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
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "job_id",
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
          "name": "job_revision",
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
            "id": "5"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "job_sequence",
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
            "id": "6",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "attempt_id",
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
            "id": "7",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 7,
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
            "id": "8"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 8,
          "name": "details",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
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
    },
    "WorkerCancel": {
      "attributes": {
        "correlation": "request",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.cancel/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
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
          "name": "control_operation_id",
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
    "WorkerCancelled": {
      "attributes": {
        "correlation": "reply",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.cancelled/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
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
          "name": "code",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "detail",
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
            "id": "3"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "outputs",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 30,
            "object": "WorkerOutputToken"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerCompleted": {
      "attributes": {
        "correlation": "reply",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.completed/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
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
          "name": "result",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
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
          "name": "outputs",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 30,
            "object": "WorkerOutputToken"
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
          "name": "dependencies",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 24,
            "object": "WorkerDependency"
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
          "name": "diagnostic",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerDependency": {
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
          "name": "name",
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
          "name": "version",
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
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerFailed": {
      "attributes": {
        "correlation": "reply",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.failed/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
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
          "name": "code",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "detail",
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
            "id": "3"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "outputs",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 30,
            "object": "WorkerOutputToken"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerFrame": {
      "attributes": {
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.frame/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0"
          },
          "default_integer": 1,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "protocol_version",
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
          "name": "session_id",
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
          "name": "sequence",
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
            "id": "3",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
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
            "id": "4",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "payload_catalog_revision",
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
            "id": "5",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "payload_descriptor",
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
          "name": "payload",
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
        },
        {
          "attributes": {
            "id": "7"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 7,
          "name": "request_id",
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
          "name": "reply_to",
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
    },
    "WorkerHello": {
      "attributes": {
        "correlation": "request",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.hello/v1"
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
          "name": "versions",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "UInt",
            "element_size": 4,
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
          "name": "host_nonce",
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
          "name": "executor",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 12,
            "object": "ExecutorBinding"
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
          "name": "limits",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 29,
            "object": "WorkerNegotiatedLimits"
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
          "name": "capabilities",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "String",
            "element_size": 4,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerInputToken": {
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
          "name": "token",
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
    "WorkerNegotiatedLimits": {
      "attributes": {},
      "fields": [
        {
          "attributes": {
            "id": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "frame_bytes",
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
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "chunk_bytes",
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
        },
        {
          "attributes": {
            "id": "2"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "queue_frames",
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
        },
        {
          "attributes": {
            "id": "3"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "heartbeat_interval_ms",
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
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "heartbeat_timeout_ms",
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
    "WorkerOutputToken": {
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
          "name": "token",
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
          "name": "media_type",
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
            "id": "3"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "claimed_sha256",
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
            "id": "4"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "claimed_bytes",
          "optional": true,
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
            "id": "5"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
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
    "WorkerPing": {
      "attributes": {
        "correlation": "request",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.ping/v1"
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
          "name": "nonce",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "fence",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerPong": {
      "attributes": {
        "correlation": "reply",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.pong/v1"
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
          "name": "nonce",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "fence",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerProgress": {
      "attributes": {
        "correlation": "event",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.progress/v1"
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
          "name": "fence",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 4,
            "object": "AttemptFence"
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
          "name": "stage_id",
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
          "name": "completed",
          "optional": true,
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
          "name": "total",
          "optional": true,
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
          "name": "fraction",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 8,
            "base_type": "Double",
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
          "name": "message",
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
    },
    "WorkerReady": {
      "attributes": {
        "correlation": "reply",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.ready/v1"
      },
      "fields": [
        {
          "attributes": {
            "id": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 0,
          "name": "selected_version",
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
          "name": "host_nonce",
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
          "name": "executor",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 12,
            "object": "ExecutorBinding"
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
          "name": "limits",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 29,
            "object": "WorkerNegotiatedLimits"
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
          "name": "capabilities",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "String",
            "element_size": 4,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    },
    "WorkerStart": {
      "attributes": {
        "correlation": "request",
        "runtime_catalog": "tools.worker/v1",
        "runtime_kind": "worker.start/v1"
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
          "name": "request_id",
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
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "job_id",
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
          "name": "attempt_id",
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
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "generation",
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
            "id": "5"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "controller_epoch",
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
            "id": "6",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "launch_id",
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
            "id": "7",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 7,
          "name": "executor",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 12,
            "object": "ExecutorBinding"
          }
        },
        {
          "attributes": {
            "id": "8",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 8,
          "name": "sources",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 17,
            "object": "RevisionPin"
          }
        },
        {
          "attributes": {
            "id": "9",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 9,
          "name": "artifacts",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 1,
            "object": "ArtifactInput"
          }
        },
        {
          "attributes": {
            "id": "10",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 10,
          "name": "input_tokens",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 28,
            "object": "WorkerInputToken"
          }
        },
        {
          "attributes": {
            "id": "11",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 11,
          "name": "parameters",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "BoundPayload"
          }
        },
        {
          "attributes": {
            "id": "12",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 12,
          "name": "budget",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 13,
            "object": "JobBudget"
          }
        }
      ],
      "namespace": "ToolsFrontend.Runtime.V1"
    }
  },
  "runtime_catalog": {
    "ArtifactDescriptor": {
      "catalog_revision": "tools.artifacts/v1",
      "correlation": null,
      "descriptor_sha256": "7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3",
      "input_type": "ToolsFrontend.Runtime.V1.ArtifactDescriptor",
      "kind": "artifact.descriptor/v1",
      "root": "ArtifactDescriptor"
    },
    "ArtifactRead": {
      "catalog_revision": "tools.artifacts/v1",
      "correlation": null,
      "descriptor_sha256": "7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3",
      "input_type": "ToolsFrontend.Runtime.V1.ArtifactRead",
      "kind": "artifact.read/v1",
      "root": "ArtifactRead"
    },
    "AttemptView": {
      "catalog_revision": "tools.jobs/v1",
      "correlation": null,
      "descriptor_sha256": "ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21",
      "input_type": "ToolsFrontend.Runtime.V1.AttemptView",
      "kind": "job.attempt/v1",
      "root": "AttemptView"
    },
    "BeginUpload": {
      "catalog_revision": "tools.artifacts/v1",
      "correlation": null,
      "descriptor_sha256": "7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3",
      "input_type": "ToolsFrontend.Runtime.V1.BeginUpload",
      "kind": "artifact.begin-upload/v1",
      "root": "BeginUpload"
    },
    "BundleManifest": {
      "catalog_revision": "tools.worker/v1",
      "correlation": null,
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.BundleManifest",
      "kind": "worker.bundle/v1",
      "root": "BundleManifest"
    },
    "CancelJob": {
      "catalog_revision": "tools.jobs/v1",
      "correlation": null,
      "descriptor_sha256": "ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21",
      "input_type": "ToolsFrontend.Runtime.V1.CancelJob",
      "kind": "job.cancel/v1",
      "root": "CancelJob"
    },
    "JobView": {
      "catalog_revision": "tools.jobs/v1",
      "correlation": null,
      "descriptor_sha256": "ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21",
      "input_type": "ToolsFrontend.Runtime.V1.JobView",
      "kind": "job.view/v1",
      "root": "JobView"
    },
    "RetryJob": {
      "catalog_revision": "tools.jobs/v1",
      "correlation": null,
      "descriptor_sha256": "ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21",
      "input_type": "ToolsFrontend.Runtime.V1.RetryJob",
      "kind": "job.retry/v1",
      "root": "RetryJob"
    },
    "RuntimeEvent": {
      "catalog_revision": "tools.jobs/v1",
      "correlation": null,
      "descriptor_sha256": "ae52562222d2db48f7b0bcad8c2253444f678781d7d2164d5738b69c66318a21",
      "input_type": "ToolsFrontend.Runtime.V1.RuntimeEvent",
      "kind": "job.event/v1",
      "root": "RuntimeEvent"
    },
    "SealUpload": {
      "catalog_revision": "tools.artifacts/v1",
      "correlation": null,
      "descriptor_sha256": "7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3",
      "input_type": "ToolsFrontend.Runtime.V1.SealUpload",
      "kind": "artifact.seal-upload/v1",
      "root": "SealUpload"
    },
    "UploadView": {
      "catalog_revision": "tools.artifacts/v1",
      "correlation": null,
      "descriptor_sha256": "7ffa23cedb2078c84e96ef96bfe4cd3411e693b91714c57a43351877085bf6e3",
      "input_type": "ToolsFrontend.Runtime.V1.UploadView",
      "kind": "artifact.upload-view/v1",
      "root": "UploadView"
    },
    "WorkerCancel": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "request",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerCancel",
      "kind": "worker.cancel/v1",
      "root": "WorkerCancel"
    },
    "WorkerCancelled": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "reply",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerCancelled",
      "kind": "worker.cancelled/v1",
      "root": "WorkerCancelled"
    },
    "WorkerCompleted": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "reply",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerCompleted",
      "kind": "worker.completed/v1",
      "root": "WorkerCompleted"
    },
    "WorkerFailed": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "reply",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerFailed",
      "kind": "worker.failed/v1",
      "root": "WorkerFailed"
    },
    "WorkerFrame": {
      "catalog_revision": "tools.worker/v1",
      "correlation": null,
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerFrame",
      "kind": "worker.frame/v1",
      "root": "WorkerFrame"
    },
    "WorkerHello": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "request",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerHello",
      "kind": "worker.hello/v1",
      "root": "WorkerHello"
    },
    "WorkerPing": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "request",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerPing",
      "kind": "worker.ping/v1",
      "root": "WorkerPing"
    },
    "WorkerPong": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "reply",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerPong",
      "kind": "worker.pong/v1",
      "root": "WorkerPong"
    },
    "WorkerProgress": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "event",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerProgress",
      "kind": "worker.progress/v1",
      "root": "WorkerProgress"
    },
    "WorkerReady": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "reply",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerReady",
      "kind": "worker.ready/v1",
      "root": "WorkerReady"
    },
    "WorkerStart": {
      "catalog_revision": "tools.worker/v1",
      "correlation": "request",
      "descriptor_sha256": "79ba0702a80fb38cfc925f78a2e10fdc2257649ff0a2ab7440e76118dfc590eb",
      "input_type": "ToolsFrontend.Runtime.V1.WorkerStart",
      "kind": "worker.start/v1",
      "root": "WorkerStart"
    }
  }
} as const;
