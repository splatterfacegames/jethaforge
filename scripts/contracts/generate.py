from pathlib import Path
from generator import generate_bundle
ROOT=Path(__file__).resolve().parents[2]
def generate():
    return generate_bundle(ROOT/'schemas/common/control.fbs',ROOT/'crates/tools-frontend-contracts/src/generated',ROOT/'packages/contracts/src/generated',ROOT/'packages/contracts/python',ROOT/'schemas/generated')
if __name__=='__main__':
    result=generate()
    print(f"Generated {len(result['objects'])} common tables.")
