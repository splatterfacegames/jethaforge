"""Reusable FlatBuffers bindings, reflection and JSON-projection generator (v1)."""
import ast, copy, hashlib, json, os, re, shutil, subprocess, tempfile, urllib.request
from pathlib import Path
from bootstrap import bootstrap, TAG

def run(*args): subprocess.run([str(bootstrap()),*map(str,args)],check=True)

def generate_bundle(schema,rust,ts,python,descriptors,includes=(),external_namespaces=None,payload_namespaces=(),python_self_prefix=None):
    # A rejected schema must leave the prior usable bundle intact.
    cache=Path(os.environ.get('TOOLS_FRONTEND_CONTRACTS_CACHE',str(Path(__file__).resolve().parents[2]/'.tools'))).expanduser().resolve()
    staging_root=cache/'contracts-generation'
    staging_root.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='bundle-',dir=staging_root) as name:
        stage=Path(name).resolve()
        if stage.parent!=staging_root.resolve():raise ValueError('Unexpected staging directory')
        temporary=[stage/'rust',stage/'ts',stage/'python',stage/'descriptors']
        result=_generate_bundle(schema,*temporary,includes=includes,external_namespaces=external_namespaces,payload_namespaces=payload_namespaces,python_self_prefix=python_self_prefix)
        for source,destination in zip(temporary,[rust,ts,python,descriptors]):
            for path in source.rglob('*'):
                if path.is_file():
                    target=destination/path.relative_to(source);target.parent.mkdir(parents=True,exist_ok=True)
                    if path.suffix in ('.rs','.ts','.py','.json'):target.write_bytes(path.read_bytes().replace(b'\r\n',b'\n'))
                    else:shutil.copyfile(path,target)
        return result

def _kebab(part):return re.sub(r'(?<!^)(?=[A-Z])','-',part).lower()
def _rust_segment(part):return re.sub(r'(?<!^)(?=[A-Z])','_',part).lower()
def _rust_namespace(namespace):return '::'.join(_rust_segment(p) for p in namespace.split('.'))
def _kebab_namespace(namespace):return '/'.join(_kebab(p) for p in namespace.split('.'))

def _include_namespaces(schema,includes):
    """Map include file stem -> declared namespace, following transitive includes."""
    search=[schema.parent,*[Path(p) for p in includes]]
    found={}
    def scan(path):
        for directive in re.findall(r'include\s+"([^"]+)"',path.read_text(encoding='utf-8')):
            for directory in search:
                candidate=(directory/directive).resolve()
                if candidate.exists():break
            else:raise ValueError(f'Unresolved include {directive} for {path.name}')
            stem=Path(directive).stem
            if stem in found:continue
            match=re.search(r'namespace\s+([A-Za-z_][\w.]*)',candidate.read_text(encoding='utf-8'))
            if match:found[stem]=match.group(1)
            scan(candidate)
    scan(schema)
    return found

def _resolve_rust_imports(rust,schema,includes,external_namespaces):
    """Point generated Rust include references at the owning module or external crate."""
    modules={schema.stem.replace('-','_')}
    namespaces=_include_namespaces(schema,includes)
    external=external_namespaces or {}
    for generated in rust.rglob('*_generated.rs'):
        text=generated.read_text(encoding='utf-8')
        def namespace_for(match):
            stem=match.group(1)
            if stem in modules:return match.group(0)
            namespace=namespaces.get(stem)
            if namespace is None:raise ValueError(f'Unresolved foreign import crate::{stem}_generated in {generated.name}')
            if namespace in external:
                path=external[namespace].get('rust')
                # Legacy consumers re-export the dependency's generated module
                # through a crate-root glob; absence keeps the shared layout.
                if not path:return match.group(0)
                return f'use {path}::*;'
            return f'use crate::{stem}_generated::{_rust_namespace(namespace)}::*;'
        text=re.sub(r'use crate::(\w+)_generated::\*;',namespace_for,text)
        for namespace,config in external.items():
            path=config.get('rust')
            if not path:continue
            segments=_rust_namespace(namespace).split('::')
            for length in range(len(segments)-1,0,-1):
                tail='::'.join(segments[-length:])
                text=re.sub(r'(?:\bsuper::)+'+re.escape(tail)+r'\b',path,text)
        generated.write_text(text,encoding='utf-8')

def _resolve_ts_imports(ts,external_namespaces):
    """Rewrite flatc's relative include imports to the declared published exports."""
    external=external_namespaces or {}
    external_dirs={_kebab_namespace(ns):ns for ns in external}
    # flatc re-exports an included namespace's barrel from the including
    # namespace's barrel as '<ns minus root segment>/<leaf>.js', not the full
    # namespace path ('export * as V1 from "./control/v1.js"').
    external_tails={tuple(_kebab(p) for p in ns.split('.')[1:]):ns for ns in external}
    for generated in ts.rglob('*.ts'):
        # flatc namespace barrels re-export included namespaces under the local
        # include stem; they are unlinked below when a namespace is external.
        if external and (generated.parent/generated.stem).is_dir():continue
        text=generated.read_text(encoding='utf-8')
        def rewrite(match):
            spec=match.group(1)
            if not spec.startswith('.'):return match.group(0)
            target=(generated.relative_to(ts).parent/spec).as_posix()
            parts=[]
            for part in target.split('/'):
                if part=='..':
                    if not parts:raise ValueError(f'Import {spec} escapes the bundle in {generated.relative_to(ts)}')
                    parts.pop()
                elif part not in ('.',''):parts.append(part)
            target='/'.join(parts)
            if (ts/target.replace('.js','.ts')).exists() or (ts/target).exists():return match.group(0)
            directory=target.rsplit('/',1)[0]
            # A missing file under an emitted namespace dir is a same-bundle
            # barrel reference whose sibling arrives from another bundle call.
            if (ts/directory).is_dir():return match.group(0)
            namespace=external_dirs.get(directory)
            if namespace is None:
                stem=target.rsplit('/',1)[1].removesuffix('.js')
                parents=directory.split('/')
                for tail,ns in external_tails.items():
                    body,leaf=tail[:-1],tail[-1]
                    if stem==leaf and (not body or parents[-len(body):]==list(body)):
                        namespace=ns
                        break
            if namespace is None:raise ValueError(f'Unresolved foreign import {spec} in {generated.relative_to(ts)}')
            return f'from "{external[namespace]["export"]}"'
        text=re.sub(r'from\s+["\']([^"\']+)["\']',rewrite,text)
        generated.write_text(text,encoding='utf-8')

def _resolve_python_imports(python,external_namespaces,self_prefix=None):
    """Prefix generated Python include imports with the owning package module."""
    external=external_namespaces or {}
    def resolve(module):
        for namespace in external:
            if module==namespace or module.startswith(namespace+'.'):
                prefix=external[namespace].get('python')
                if not prefix:return module
                return prefix+'.'+module
        # An already-rewritten foreign or own module must not resolve again.
        for config in external.values():
            prefix=config.get('python')
            if prefix and (module==prefix or module.startswith(prefix+'.')):return module
        if self_prefix and module.startswith(self_prefix+'.'):return module
        relative=Path(*module.split('.'))
        if relative.parent!=Path('.') and (python/relative.parent).is_dir():
            # A sibling module under an emitted namespace dir is generated by a
            # separate bundle call that shares this namespace.
            return module
        if (python/(relative.with_suffix('.py'))).exists() or (python/relative/'__init__.py').exists() or (python/relative).is_dir():
            # Bundles nested under a package's generated/ dir fully qualify their
            # own imports so their namespace never claims the top level.
            if self_prefix:return self_prefix+'.'+module
            return module
        if not module[0].isupper():return module
        raise ValueError(f'Unresolved foreign import {module} in generated Python')
    # Own-namespace module paths appear bare inside generated method bodies;
    # qualify them before the line-level import rewrites so all resolve once.
    own=set()
    if self_prefix:
        for path in python.rglob('*.py'):
            if path.name!='__init__.py':
                own.add('.'.join(path.relative_to(python).parent.parts))
    for generated in python.rglob('*.py'):
        text=generated.read_text(encoding='utf-8')
        for namespace in own:
            text=re.sub(r'\b'+re.escape(namespace)+r'\.',self_prefix+'.'+namespace+'.',text)
        text=re.sub(r'(\bfrom\s+)([A-Za-z_][\w.]+)(\s+import\s)',lambda m:m.group(1)+resolve(m.group(2))+m.group(3),text)
        text=re.sub(r'(?m)(^[ \t]*import\s+)([A-Za-z_][\w.]+)',lambda m:m.group(1)+resolve(m.group(2)),text)
        generated.write_text(text,encoding='utf-8')

def _generate_bundle(schema,rust,ts,python,descriptors,includes=(),external_namespaces=None,payload_namespaces=(),python_self_prefix=None):
    external_namespaces=external_namespaces or {}
    for d in [rust,ts,python,descriptors]:d.mkdir(parents=True,exist_ok=True)
    flags=[item for p in includes for item in ['-I',p]]
    run('--rust','--gen-object-api','--gen-name-strings','--rust-serialize',*flags,'-o',rust,schema)
    run('--ts','--gen-object-api','--gen-name-strings',*flags,'-o',ts,schema)
    run('--python','--gen-object-api',*flags,'-o',python,schema)
    run('--binary','--schema','--bfbs-comments','--bfbs-builtins',*flags,'-o',descriptors,schema)
    _resolve_rust_imports(rust,schema,includes,external_namespaces)
    _resolve_ts_imports(ts,external_namespaces)
    _resolve_python_imports(python,external_namespaces,python_self_prefix)
    reflection=Path(__file__).parent/'vendor/reflection.fbs'
    if not reflection.exists():
        reflection.parent.mkdir(parents=True,exist_ok=True)
        reflection.write_bytes(urllib.request.urlopen(f'https://raw.githubusercontent.com/google/flatbuffers/{TAG}/reflection/reflection.fbs').read())
    run('--json','--strict-json','--defaults-json','-o',descriptors,reflection,'--',descriptors/(schema.stem+'.bfbs'))
    descriptor=json.loads((descriptors/(schema.stem+'.json')).read_text(encoding='utf-8'))
    objects=descriptor['objects']
    if any(obj['is_struct'] for obj in objects):raise ValueError('This projection generator supports evolving tables, not fixed structs')
    if len({obj['name'].split('.')[-1] for obj in objects})!=len(objects):
        raise ValueError('Colliding short root names: register separate bundles or rename the colliding types')
    def attrs(value):return {a['key']:a['value'] for a in value.get('attributes',[])}
    metadata={'generator_version':1,'descriptor_sha256':hashlib.sha256((descriptors/(schema.stem+'.bfbs')).read_bytes()).hexdigest(),'objects':{},'catalog':{},'enums':{},'identifiers':{}}
    if payload_namespaces:metadata['payload_catalog']={}
    if descriptor.get('root_table') and descriptor.get('file_ident'):
        metadata['identifiers'][descriptor['root_table']['name'].split('.')[-1]]=descriptor['file_ident']
    for i,e in enumerate(descriptor['enums']):
        metadata['enums'][str(i)]={'name':e['name'].split('.')[-1],'namespace':e['name'].rsplit('.',1)[0],'values':{v['name']:v['value'] for v in e['values']}}
    for obj in objects:
        name=obj['name'].split('.')[-1];fields=[]
        namespace=obj['name'].rsplit('.',1)[0]
        generated_defaults={}
        generated_python=python.joinpath(*namespace.split('.'),name+'.py')
        if generated_python.exists():
            syntax=ast.parse(generated_python.read_text(encoding='utf-8'))
            cls=next(n for n in syntax.body if isinstance(n,ast.ClassDef) and n.name==name+'T')
            init=next(n for n in cls.body if isinstance(n,ast.FunctionDef) and n.name=='__init__')
            for argument,default in zip(init.args.args[-len(init.args.defaults):],init.args.defaults):
                try:generated_defaults[argument.arg]=ast.literal_eval(default)
                except (ValueError,TypeError):pass
        for f in sorted(obj['fields'],key=lambda f:f['id']):
            t=f['type'].copy()
            supported={'Bool','Byte','UByte','Short','UShort','Int','UInt','Long','ULong','Float','Double','String','Vector','Obj'}
            if t['base_type'] not in supported or (t['base_type']=='Vector' and t['element'] not in supported-{'Vector'}):raise ValueError('Unsupported reflection field type')
            if t['base_type']=='Obj' or t.get('element')=='Obj':t['object']=objects[t['index']]['name'].split('.')[-1]
            integer_default=f.get('default_integer',0)
            camel=re.sub(r'_([a-z])',lambda m:m[1].upper(),f['name'])
            if t['base_type'] in ('ULong','Long') and not f.get('optional') and not f.get('deprecated') and camel in generated_defaults and generated_defaults[camel]!=integer_default:
                raise ValueError(f"FlatBuffers reflection default disagrees with generated binding for {obj['name']}.{f['name']}; this compiler cannot safely project this schema")
            if t['base_type'] in ('ULong','Long'):integer_default=str(integer_default)
            fields.append({'name':f['name'],'id':f['id'],'type':t,'required':f.get('required',False),'deprecated':f.get('deprecated',False),'optional':f.get('optional',False),'default_integer':integer_default,'default_real':f.get('default_real',0),'attributes':attrs(f)})
        metadata['objects'][name]={'fields':fields,'attributes':attrs(obj),'namespace':obj['name'].rsplit('.',1)[0]}
        if 'action_kind' in attrs(obj):metadata['catalog'][attrs(obj)['catalog_revision']+'|'+attrs(obj)['action_kind']]=name
    # Payload roots are bound only from the namespaces the caller owns; included
    # tables keep their foreign bundle's binding and are never re-pinned here.
    bindings={}
    for obj in objects:
        a=attrs(obj);namespace=obj['name'].rsplit('.',1)[0]
        pair=('payload_catalog' in a,'payload_kind' in a)
        if pair[0]!=pair[1]:raise ValueError(f"Incomplete payload attributes on {obj['name']}")
        if not pair[0]:continue
        if 'action_kind' in a or 'runtime_catalog' in a or 'runtime_kind' in a:
            raise ValueError(f"{obj['name']} cannot be both an operation and a payload root")
        catalog,kind=a['payload_catalog'],a['payload_kind']
        if not isinstance(catalog,str) or not isinstance(kind,str) or not catalog or not kind or '|' in catalog or '|' in kind:
            raise ValueError(f"Malformed payload registration on {obj['name']}")
        if namespace not in payload_namespaces:continue
        if catalog+'|'+kind in bindings:raise ValueError(f'Duplicate payload binding {catalog}|{kind}')
        bindings[catalog+'|'+kind]=obj['name'].split('.')[-1]
    if payload_namespaces:
        for root in metadata.get('identifiers',{}):
            if root not in bindings.values():raise ValueError(f'File identifier root {root} is not a payload root')
        for key,name in bindings.items():
            catalog,kind=key.split('|',1)
            metadata['payload_catalog'][key]={'catalog_revision':catalog,'kind':kind,'descriptor_sha256':metadata['descriptor_sha256'],'root':name,'input_type':metadata['objects'][name]['namespace']+'.'+name}
    # Dependency identifiers come from their descriptors, not duplicated annotations.
    for namespace,config in external_namespaces.items():
        dependency=json.loads(Path(config['metadata']).read_text(encoding='utf-8'))
        metadata['identifiers'].update(dependency['identifiers'])
    content=json.dumps(metadata,indent=2,sort_keys=True)+'\n'
    (descriptors/'projection.json').write_text(content,encoding='utf-8')
    (ts/'metadata.ts').write_text('// Generated from BFBS; do not edit.\nexport const metadata = '+content.rstrip()+' as const;\n',encoding='utf-8')
    (python/'metadata.json').write_text(content,encoding='utf-8')
    if payload_namespaces:
        records=[metadata['payload_catalog'][key] for key in sorted(metadata['payload_catalog'])]
        (descriptors/'payloads.json').write_text(json.dumps(records,indent=2,sort_keys=True)+'\n',encoding='utf-8')
        (ts/'payloads.ts').write_text('// Generated from BFBS; do not edit.\nexport const payloads = '+json.dumps(records,indent=2,sort_keys=True).rstrip()+' as const;\n',encoding='utf-8')
        (python/'payloads.json').write_text(json.dumps(records,indent=2,sort_keys=True)+'\n',encoding='utf-8')
        consts=[]
        for name,obj in metadata['objects'].items():
            if obj['namespace'] not in payload_namespaces:continue
            for f in obj['fields']:
                if f['deprecated']:continue
                consts.append((re.sub(r'(?<!^)(?=[A-Z])','_',name).upper()+'_'+f['name'].upper(),f['id']))
        rust_code='// Generated from BFBS; do not edit.\n'+''.join(f'pub const {n}: u16 = {i};\n' for n,i in consts)
        (rust/'field_ids.rs').write_text(rust_code,encoding='utf-8')
        (ts/'field-ids.ts').write_text('// Generated from BFBS; do not edit.\n'+''.join(f'export const {n} = {i};\n' for n,i in consts),encoding='utf-8')
        (python/'field_ids.py').write_text('# Generated from BFBS; do not edit.\n'+''.join(f'{n} = {i}\n' for n,i in consts),encoding='utf-8')
        (descriptors/'field-ids.json').write_text(json.dumps({n:i for n,i in consts},indent=2,sort_keys=True)+'\n',encoding='utf-8')
    barrel='// Generated from BFBS; do not edit.\n';exports=set()
    for name,obj in {**metadata['objects'],**{e['name']:e for e in metadata['enums'].values()}}.items():
        namespace=obj['namespace']
        if namespace in external_namespaces:exports.add(external_namespaces[namespace]['export']);continue
        path='/'.join(_kebab(part) for part in namespace.split('.'))+'/'+_kebab(name)
        barrel+=f'export * from "./{path}";\n'
        # flatc namespace barrel cannot resolve separately packaged include namespaces.
        if external_namespaces:(ts/('/'.join(_kebab(p) for p in namespace.split('.'))+'.ts')).unlink(missing_ok=True)
    for export in sorted(exports):barrel+=f'export * from "{export}";\n'
    (ts/'bindings.ts').write_text(barrel,encoding='utf-8')
    registry='// Generated from BFBS; do not edit.\nimport * as bindings from "./bindings";\n'
    registry+='export const objectTypes = { '+', '.join(n+': bindings.'+n+'T' for n in sorted(metadata['objects']))+' };\n'
    (ts/'registry.ts').write_text(registry,encoding='utf-8')
    generate_rust(metadata,rust,external_namespaces)
    generate_json_schema(metadata,descriptors)
    return metadata

def generate_json_schema(metadata,directory):
    def scalar(t):
        base=t['base_type']
        if base=='Obj':return {'$ref':'#/$defs/'+t['object']}
        if base=='Vector':return {'type':'array','maxItems':1000000,'items':scalar({**t,'base_type':t['element']})}
        if base in ('Long','ULong'):return {'type':'string','pattern':r'^(0|[1-9][0-9]*)$' if base=='ULong' else r'^-?(0|[1-9][0-9]*)$','description':'Exact 64-bit decimal integer; runtime enforces range.'}
        if base=='String':return {'type':'string'}
        if base=='Bool':return {'type':'boolean'}
        if base in ('Double','Float'):return {'type':'number'}
        enum=metadata['enums'].get(str(t.get('index',-1)))
        if enum:return {'enum':list(enum['values'])+list(enum['values'].values())}
        ranges={'UByte':(0,255),'Byte':(-128,127),'UShort':(0,65535),'Short':(-32768,32767),'UInt':(0,2**32-1),'Int':(-2**31,2**31-1)}
        low,high=ranges[base];return {'type':'integer','minimum':low,'maximum':high}
    definitions={}
    for name,obj in metadata['objects'].items():
        if 'json_wrapper' in obj['attributes']:definitions[name]={'type':'number'};continue
        props={};required=[]
        for f in obj['fields']:
            if f['deprecated']:continue
            prop=scalar(f['type'])
            if f['required']:required.append(f['name'])
            elif f['optional'] or f['type']['base_type'] in ('Obj','String','Vector'):prop={'anyOf':[prop,{'type':'null'}]}
            if f['attributes'].get('units'):prop['description']='SI unit: '+f['attributes']['units']
            props[f['name']]=prop
        definitions[name]={'type':'object','additionalProperties':False,'properties':props,'required':required}
    if metadata['catalog'] and 'OperationRequest' in definitions:
        envelope=definitions['OperationRequest'];variants=[]
        for binding,root in sorted(metadata['catalog'].items()):
            variant=copy.deepcopy(envelope)
            revision,kind=binding.split('|',1)
            variant['properties']['kind']={'const':kind}
            variant['properties']['catalog_revision']={'const':revision}
            variant['properties']['parameters']={'$ref':'#/$defs/'+root}
            variants.append(variant)
        definitions['OperationRequest']={'oneOf':variants}
    schema={'$schema':'https://json-schema.org/draft/2020-12/schema','$defs':definitions}
    (directory/'json-schema.json').write_text(json.dumps(schema,indent=2,sort_keys=True)+'\n',encoding='utf-8')
    catalog=[{'catalog_revision':key.split('|')[0],'kind':key.split('|')[1],'input_type':metadata['objects'][name]['namespace']+'.'+name,'descriptor_sha256':metadata['descriptor_sha256'],'input_json_schema':{'$ref':'json-schema.json#/$defs/'+name}} for key,name in sorted(metadata['catalog'].items())]
    (directory/'catalog.json').write_text(json.dumps(catalog,indent=2,sort_keys=True)+'\n',encoding='utf-8')
def generate_rust(metadata,directory,external_namespaces=None):
    code='// Generated from BFBS; do not edit.\nuse crate::*;\nuse serde_json::Value;\n'
    # Foreign include objects appear in the descriptor; their generated T types
    # resolve through the owning crate's re-exported namespace.
    for config in (external_namespaces or {}).values():
        path=config.get('rust')
        if path:code+=f'use {path}::*;\n'
    scalar={'Bool':'bool','UByte':'u8','Byte':'i8','UShort':'u16','Short':'i16','UInt':'u32','Int':'i32','ULong':'u64','Long':'i64','Float':'f32','Double':'f64'}
    def expression(t,v):
        base=t['base_type']
        if base=='String': return f'{v}.as_str().unwrap().to_owned()'
        if base=='Obj': return f'parse_{t["object"]}({v})'
        if base=='Vector':
            element={**t,'base_type':t['element']}
            return f'{v}.as_array().unwrap().iter().map(|v| {expression(element,"v")}).collect()'
        accessor='as_bool' if base=='Bool' else 'as_f64' if base in ('Double','Float') else 'as_i64' if base in ('Byte','Short','Int','Long') else 'as_u64'
        expr=f'{v}.{accessor}().unwrap() as {scalar[base]}'
        if t.get('index',-1)>=0 and str(t['index']) in metadata['enums']:
            expr=metadata['enums'][str(t['index'])]['name']+'('+expr+')'
        return expr
    for name,obj in metadata['objects'].items():
        code+=f'#[allow(non_snake_case)]\nfn parse_{name}(v: &Value) -> {name}T {{ let mut result = {name}T::default();\n'
        for f in obj['fields']:
            if f['deprecated']:continue
            v='value'; expr=expression(f['type'],v)
            base=f['type']['base_type']
            if base=='Obj': expr='Box::new('+expr+')'
            if not f['required'] and (base in ('String','Obj','Vector') or f['optional']): expr='Some('+expr+')'
            reserved={'type','match','ref','self','Self','super','crate','mod','move','async','await','loop','fn','pub','use','in','let','where','struct','enum','return','impl','const','static','trait','unsafe','extern','break','continue','else','if','while','for','dyn','as','true','false','abstract','become','box','do','final','macro','override','priv','typeof','unsized','virtual','yield','try'}
            field=f['name']+'_' if f['name'] in reserved else f['name']
            code+=f'if let Some(value) = v.get("{f["name"]}").filter(|v| !v.is_null()) {{ result.{field} = {expr}; }}\n'
        code+='result }\n'
    code+='pub(crate) fn encode_raw(name:&str,v:&Value)->Result<Vec<u8>,String>{ let mut b=flatbuffers::FlatBufferBuilder::new(); match name {\n'
    for name in metadata['objects']:
        identifier=metadata['identifiers'].get(name)
        code+=f'"{name}"=>{{let value=parse_{name}(v); let root=value.pack(&mut b); b.finish(root, '+('Some("'+identifier+'")' if identifier else 'None')+');},\n'
    code+=' _=>return Err("Unknown root".into()) } Ok(b.finished_data().to_vec()) }\n'
    code+='pub(crate) fn decode_raw(name:&str,b:&[u8])->Result<Value,String>{let options=flatbuffers::VerifierOptions {max_depth:64,max_tables:100000,max_apparent_size:64*1024*1024,..Default::default()}; match name {\n'
    for name in metadata['objects']:
        code+=f'"{name}"=>serde_json::to_value(flatbuffers::root_with_opts::<{name}>(&options,b).map_err(|e|e.to_string())?).map_err(|e|e.to_string()),\n'
    code+=' _=>Err("Unknown root".into()) }}\n'
    (directory/'projection_generated.rs').write_text(code)
