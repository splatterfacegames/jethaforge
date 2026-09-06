"""Acquire verified OCR resources without installing global software.

The JSON files here describe build resources, not an application IPC protocol.
Python packaging/worker distribution is owned by the shared runtime integrator.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile
from urllib.request import urlopen

MANIFEST = Path(__file__).with_name('runtime-manifest.json')


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream,'sha256').hexdigest()


def acquire(entry, target):
    if target.exists():
        if target.stat().st_size == entry['bytes'] and digest(target) == entry['sha256']: return
        raise ValueError(f'Cached resource digest mismatch: {target.name}')
    target.parent.mkdir(parents=True,exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=target.parent,delete=False) as output:
        staged = Path(output.name)
        with urlopen(entry['url'],timeout=60) as response:
            total = 0
            while block := response.read(1024*1024):
                total += len(block)
                if total > entry['bytes']: raise ValueError('Resource exceeds pinned byte count')
                output.write(block)
    if staged.stat().st_size != entry['bytes'] or digest(staged) != entry['sha256']:
        raise ValueError('Downloaded resource digest mismatch')
    staged.replace(target)


def bootstrap(root, seven_zip, verify=False):
    from tools_frontend_documents.ocr import load_runtime
    root = Path(root).resolve()
    if verify:
        return load_runtime(root)
    manifest = json.loads(MANIFEST.read_text(encoding='utf-8'))
    root.mkdir(parents=True,exist_ok=True)
    if (root/'runtime-files.json').exists(): return load_runtime(root)
    archive = root/'downloads'/'tesseract-5.5.3.exe'
    acquire(manifest['tesseract'],archive)
    destination = root/'tesseract'
    destination.mkdir(exist_ok=True)
    # The verified upstream archive is extracted, never executed as an installer.
    subprocess.run([str(seven_zip),'x',str(archive),f'-o{destination}','-y'],
                   check=True,stdout=subprocess.DEVNULL,timeout=120)
    for name,entry in manifest['models'].items():
        # Installer may contain different model generations. Keep our pinned set
        # separate so no implicit tessdata search selects an unrecorded model.
        acquire(entry,root/'models'/f'{name}.traineddata')
    for folder in ('configs','tessconfigs'):
        import shutil
        source = destination/'tessdata'/folder
        if source.exists(): shutil.copytree(source,root/'models'/folder,dirs_exist_ok=True)
    files = {}
    for base in (destination,root/'models'):
        for path in sorted(base.rglob('*')):
            if path.is_file(): files[str(path.relative_to(root)).replace('\\','/')] = digest(path)
    record = {'executable':'tesseract/tesseract.exe','tessdata':'models','files':files,
              'models':{key:val['sha256'] for key,val in manifest['models'].items()},
              'archive_sha256':manifest['tesseract']['sha256']}
    (root/'runtime-files.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
    return load_runtime(root)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--root',type=Path,required=True)
    parser.add_argument('--seven-zip',type=Path,default=Path(r'C:\Program Files\7-Zip\7z.exe'))
    parser.add_argument('--verify',action='store_true')
    args = parser.parse_args()
    runtime = bootstrap(args.root,args.seven_zip,args.verify)
    print(runtime.executable)
