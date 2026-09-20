// Generated from BFBS; do not edit.
export const metadata = {
  "catalog": {},
  "descriptor_sha256": "cadefdf4a39fe86bddd5c50d1b0f7cd88acfb6237363547ecf475357996c7966",
  "enums": {
    "0": {
      "name": "FixtureCheck",
      "namespace": "App.Fixture.V1",
      "values": {
        "Ready": 1,
        "Settled": 2,
        "Unset": 0
      }
    }
  },
  "generator_version": 1,
  "identifiers": {
    "RawFixture": "TFX1"
  },
  "objects": {
    "FixtureChild": {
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
          "name": "flag",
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
      "namespace": "App.Fixture.V1"
    },
    "RawFixture": {
      "attributes": {
        "payload_catalog": "tools.fixtures/v1",
        "payload_kind": "fixture.raw/v1"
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
          "name": "reading",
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
          "name": "samples",
          "optional": true,
          "required": false,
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
            "id": "2"
          },
          "default_integer": "0",
          "default_real": 0.0,
          "deprecated": false,
          "id": 2,
          "name": "id",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 3,
          "name": "ids",
          "optional": true,
          "required": false,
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
            "id": "4"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 4,
          "name": "flag",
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
        },
        {
          "attributes": {
            "id": "5"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 5,
          "name": "state",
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
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 6,
          "name": "states",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "UByte",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0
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
          "name": "child",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Obj",
            "element": "None",
            "element_size": 1,
            "fixed_length": 0,
            "index": 0,
            "object": "FixtureChild"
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
          "name": "children",
          "optional": true,
          "required": false,
          "type": {
            "base_size": 4,
            "base_type": "Vector",
            "element": "Obj",
            "element_size": 4,
            "fixed_length": 0,
            "index": 0,
            "object": "FixtureChild"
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
          "name": "name",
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
            "id": "10",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 10,
          "name": "required_samples",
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
            "id": "11",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 11,
          "name": "required_name",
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
      "namespace": "App.Fixture.V1"
    },
    "RawFixtureSibling": {
      "attributes": {
        "payload_catalog": "tools.fixtures/v1",
        "payload_kind": "fixture.sibling/v1"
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
          "name": "reading",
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
            "id": "1",
            "required": "0"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "required_samples",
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
      "namespace": "App.Fixture.V1"
    }
  },
  "payload_catalog": {
    "tools.fixtures/v1|fixture.raw/v1": {
      "catalog_revision": "tools.fixtures/v1",
      "descriptor_sha256": "cadefdf4a39fe86bddd5c50d1b0f7cd88acfb6237363547ecf475357996c7966",
      "input_type": "App.Fixture.V1.RawFixture",
      "kind": "fixture.raw/v1",
      "root": "RawFixture"
    },
    "tools.fixtures/v1|fixture.sibling/v1": {
      "catalog_revision": "tools.fixtures/v1",
      "descriptor_sha256": "cadefdf4a39fe86bddd5c50d1b0f7cd88acfb6237363547ecf475357996c7966",
      "input_type": "App.Fixture.V1.RawFixtureSibling",
      "kind": "fixture.sibling/v1",
      "root": "RawFixtureSibling"
    }
  }
} as const;
