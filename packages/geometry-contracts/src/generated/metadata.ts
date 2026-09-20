// Generated from BFBS; do not edit.
export const metadata = {
  "catalog": {},
  "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
  "enums": {
    "0": {
      "name": "Check",
      "namespace": "App.Geometry.V1",
      "values": {
        "Fail": 2,
        "NotChecked": 0,
        "Pass": 1
      }
    }
  },
  "generator_version": 1,
  "identifiers": {
    "MeshArtifact": "TGM1"
  },
  "objects": {
    "Matrix4d": {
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
          "name": "values",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "MeshArtifact": {
      "attributes": {
        "payload_catalog": "tools.geometry/v1",
        "payload_kind": "geometry.mesh/v1"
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
          "name": "data",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 2,
            "object": "MeshData"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "MeshData": {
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
          "name": "positions",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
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
          "name": "triangles",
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
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "vertex_ids",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "ULong",
            "element_size": 8,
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
          "name": "face_ids",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "ULong",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "MeshDiagnostic": {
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
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "target",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 8,
            "object": "OptionalU64"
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
          "name": "detail",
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
      "namespace": "App.Geometry.V1"
    },
    "MeshProfileRecord": {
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
          "name": "position_tolerance",
          "optional": false,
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
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "relative_tolerance",
          "optional": false,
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
            "id": "2"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "max_vertices",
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
          "name": "max_triangles",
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
          "name": "max_work",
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
      "namespace": "App.Geometry.V1"
    },
    "MeshTopology": {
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
          "name": "vertex_ids",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "ULong",
            "element_size": 8,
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
          "name": "triangles",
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
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "face_ids",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "ULong",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "MeshValidationRecord": {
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
          "name": "finite",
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
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "nondegenerate",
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
            "id": "2"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "edge_manifold",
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
            "id": "3"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "vertex_manifold",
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
          "name": "oriented",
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
            "id": "5"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "self_intersection_free",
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
            "id": "6"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "components",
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
            "id": "7",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 7,
          "name": "boundary_edges",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "ULong",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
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
          "name": "diagnostics",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 3,
            "object": "MeshDiagnostic"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "OptionalJointIndex": {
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
          "name": "value",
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
      "namespace": "App.Geometry.V1"
    },
    "OptionalU64": {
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
          "name": "value",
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
      "namespace": "App.Geometry.V1"
    },
    "Point3d": {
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
          "name": "values",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "PoseArtifact": {
      "attributes": {
        "payload_catalog": "tools.geometry/v1",
        "payload_kind": "geometry.pose/v1"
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
          "name": "data",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 11,
            "object": "PoseData"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "PoseData": {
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
          "name": "local",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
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
          "name": "morph_weights",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "RigArtifact": {
      "attributes": {
        "payload_catalog": "tools.geometry/v1",
        "payload_kind": "geometry.rig/v1"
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
          "name": "data",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 13,
            "object": "RigData"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "RigData": {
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
          "name": "joints",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 14,
            "object": "RigJoint"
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
          "name": "inverse_bind",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "RigJoint": {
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
          "name": "id",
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
          "name": "parent",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 7,
            "object": "OptionalJointIndex"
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
          "name": "rest_local",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0,
            "object": "Matrix4d"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "SkinArtifact": {
      "attributes": {
        "payload_catalog": "tools.geometry/v1",
        "payload_kind": "geometry.skin/v1"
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
          "name": "data",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 16,
            "object": "SkinData"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "SkinData": {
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
          "name": "vertex_offsets",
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
          "name": "joint_indices",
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
            "id": "2",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "weights",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Double",
            "element_size": 8,
            "fixed_length": 0,
            "index": -1
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "SkinSpaceData": {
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
          "name": "rig_to_world",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0,
            "object": "Matrix4d"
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
          "name": "mesh_to_world",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0,
            "object": "Matrix4d"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    },
    "TopologyArtifact": {
      "attributes": {
        "payload_catalog": "tools.geometry/v1",
        "payload_kind": "geometry.topology/v1"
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
          "name": "data",
          "optional": false,
          "required": true,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 5,
            "object": "MeshTopology"
          }
        }
      ],
      "namespace": "App.Geometry.V1"
    }
  },
  "payload_catalog": {
    "tools.geometry/v1|geometry.mesh/v1": {
      "catalog_revision": "tools.geometry/v1",
      "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
      "input_type": "App.Geometry.V1.MeshArtifact",
      "kind": "geometry.mesh/v1",
      "root": "MeshArtifact"
    },
    "tools.geometry/v1|geometry.pose/v1": {
      "catalog_revision": "tools.geometry/v1",
      "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
      "input_type": "App.Geometry.V1.PoseArtifact",
      "kind": "geometry.pose/v1",
      "root": "PoseArtifact"
    },
    "tools.geometry/v1|geometry.rig/v1": {
      "catalog_revision": "tools.geometry/v1",
      "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
      "input_type": "App.Geometry.V1.RigArtifact",
      "kind": "geometry.rig/v1",
      "root": "RigArtifact"
    },
    "tools.geometry/v1|geometry.skin/v1": {
      "catalog_revision": "tools.geometry/v1",
      "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
      "input_type": "App.Geometry.V1.SkinArtifact",
      "kind": "geometry.skin/v1",
      "root": "SkinArtifact"
    },
    "tools.geometry/v1|geometry.topology/v1": {
      "catalog_revision": "tools.geometry/v1",
      "descriptor_sha256": "d5d9fad7ffd810131698e274ac3a8efea90c5bb8e39b68da4d796f9239ba2393",
      "input_type": "App.Geometry.V1.TopologyArtifact",
      "kind": "geometry.topology/v1",
      "root": "TopologyArtifact"
    }
  }
} as const;
