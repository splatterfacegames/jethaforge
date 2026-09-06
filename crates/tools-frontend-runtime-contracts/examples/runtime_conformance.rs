use serde_json::Value;
use std::path::PathBuf;
use tools_frontend_runtime_contracts::runtime_codec;
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let fixtures: Value = serde_json::from_slice(&std::fs::read(&args[2]).unwrap()).unwrap();
    let directory = PathBuf::from(&args[3]);
    let codec = runtime_codec();
    std::fs::create_dir_all(&directory).unwrap();
    for (root, value) in fixtures.as_object().unwrap() {
        let own = codec.encode_json(root, value).unwrap();
        let path = directory.join(format!("{root}.bin"));
        if args[1] == "emit" {
            std::fs::write(path, &own).unwrap();
        } else {
            let foreign = std::fs::read(path).unwrap();
            assert_eq!(
                codec.decode_json(root, &foreign).unwrap(),
                codec.decode_json(root, &own).unwrap(),
                "{root}"
            );
        }
    }
}
