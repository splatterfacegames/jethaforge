// Generated from BFBS; do not edit.
export const metadata = {
  "catalog": {},
  "descriptor_sha256": "8dbb35dbdadf7ce8180ea767eb18635e6e687b783857d3a5098779cba395ccd4",
  "enums": {},
  "generator_version": 1,
  "identifiers": {
    "RetainedRuntimePayload": "RTF1"
  },
  "objects": {
    "RetainedRuntimePayload": {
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
        },
        {
          "attributes": {
            "id": "1"
          },
          "default_integer": 0,
          "default_real": 0.0,
          "deprecated": false,
          "id": 1,
          "name": "note",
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
      "namespace": "RuntimeFixture.V1"
    }
  }
} as const;
