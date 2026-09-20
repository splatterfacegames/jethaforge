"""Descriptor-driven JSON projection; generated classes supply wire builders."""
import copy, importlib, math, re, struct
import flatbuffers
from . import raw as _raw
from .payload import RawPayloadDispatch, RegisteredRawCodec

class Codec:
    def __init__(self, metadata, *, max_bytes=16777216, max_depth=64, max_string_bytes=16777216, string_limits=None):
        if not isinstance(max_bytes,int) or not 8<=max_bytes<=16777216 or not isinstance(max_depth,int) or not 1<=max_depth<=64: raise ValueError('Invalid codec limits')
        self.max_bytes=max_bytes;self.max_depth=max_depth
        self.max_string_bytes=max_string_bytes;self.string_limits=dict(string_limits or {})
        if not isinstance(max_string_bytes,int) or not 1<=max_string_bytes<=16777216 or any(not isinstance(n,int) or not 1<=n<=16777216 for n in self.string_limits.values()): raise ValueError('Invalid string limits')
        self.metadata = copy.deepcopy(metadata)
    def binding(self, value):
        key=value.get('catalog_revision','')+'|'+value.get('kind','')
        if key not in self.metadata['catalog']: raise ValueError('SCHEMA_INCOMPATIBLE')
        return self.metadata['catalog'][key]
    @staticmethod
    def envelope(value):
        if value.get('schema')!='app.operation-request/v1' or value.get('protocol_version')!='1': raise ValueError('PROTOCOL_INCOMPATIBLE')
    def scalar(self,t,value):
        base=t['base_type']
        if base=='String':
            if not isinstance(value,str): raise ValueError('Expected string')
            return value
        if base=='Bool':
            if not isinstance(value,bool): raise ValueError('Expected bool')
            return value
        if base in ('Double','Float'):
            if isinstance(value,bool) or not isinstance(value,(int,float)) or not math.isfinite(value): raise ValueError('Expected finite quantity')
            if base=='Float' and abs(value)>3.4028234663852886e38: raise ValueError('Float overflow')
            return float(value) if value else 0.0
        if base in ('ULong','Long'):
            if not isinstance(value,str) or not re.fullmatch(r'-?(0|[1-9][0-9]*)',value): raise ValueError('int64 must be a decimal string')
            n=int(value); signed=base=='Long'
            if str(n)!=value or n<(-(1<<63) if signed else 0) or n>((1<<63)-1 if signed else (1<<64)-1): raise ValueError('int64 outside range')
            return n
        enum=self.metadata['enums'].get(str(t.get('index',-1)))
        if enum:
            if isinstance(value,str): value=enum['values'].get(value)
            if value not in enum['values'].values(): raise ValueError('Unknown enum')
        ranges={'UByte':(0,255),'Byte':(-128,127),'UShort':(0,65535),'Short':(-32768,32767),'UInt':(0,2**32-1),'Int':(-2**31,2**31-1)}
        if isinstance(value,bool) or not isinstance(value,int) or base not in ranges or not ranges[base][0]<=value<=ranges[base][1]: raise ValueError('Integer outside range')
        return value
    def object(self,name,value,depth=0):
        if depth>=self.max_depth: raise ValueError('Maximum depth exceeded')
        definition=self.metadata['objects'][name]
        wrapper=definition['attributes'].get('json_wrapper')
        if wrapper: value={wrapper:value}
        if not isinstance(value,dict): raise ValueError('Expected object')
        if set(value)-{f['name'] for f in definition['fields'] if not f.get('deprecated')}: raise ValueError('Unknown field')
        module=importlib.import_module(definition['namespace']+'.'+name)
        obj=getattr(module,name+'T')()
        for f in definition['fields']:
            if f.get('deprecated'):continue
            v=value.get(f['name']); t=f['type']; base=t['base_type']
            if v is None:
                if f['required']: raise ValueError('Required '+f['name'])
                continue
            if base=='Obj': v=self.object(t['object'],v,depth+1)
            elif base=='Vector':
                if not isinstance(v,list) or len(v)>1000000: raise ValueError('Invalid vector')
                v=[self.object(t['object'],e,depth+1) if t['element']=='Obj' else self.scalar({**t,'base_type':t['element']},e) for e in v]
                if t['element']=='String' and any(len(e.encode('utf-8'))>self.string_limits.get(f['name'],self.max_string_bytes) for e in v): raise ValueError('String limit exceeded')
            else: v=self.scalar(t,v)
            if base=='String' and len(v.encode('utf-8'))>self.string_limits.get(f['name'],self.max_string_bytes): raise ValueError('String limit exceeded')
            setattr(obj,re.sub(r'_([a-z])',lambda m:m[1].upper(),f['name']),v)
        return obj
    def encode_json(self,root,value):
        if root=='OperationRequest':
            self.envelope(value)
            value={**value,'parameters':list(self.encode_json(self.binding(value),value['parameters']))}
        builder=flatbuffers.Builder(1024)
        offset=self.object(root,value).Pack(builder)
        identifier=self.metadata.get('identifiers',{}).get(root)
        builder.Finish(offset,file_identifier=identifier.encode('ascii') if identifier else None)
        data=bytes(builder.Output())
        if len(data)>self.max_bytes: raise ValueError('LIMIT_EXCEEDED')
        return data
    def inspect_operation(self,data):
        return self.decode_json("OperationRequest",data,False)
    def verify_root(self,root,data):
        """Strict raw verification of one buffer against this codec's descriptor:
        root identifier, enum membership and bounded traversal without building
        the projected table graph. A momentary check, not a durable capability."""
        _raw.verify(self.metadata,root,data)
    def verify_root_with_budget(self,root,data,limits=None,budget=None,initial_depth=0):
        """One cumulative budget can span several independent raw roots and aliases.
        Limits, initial depth and an already-exhausted budget are rejected at entry."""
        _raw.verify(self.metadata,root,data,limits,budget,initial_depth)
    def decode_json(self,root,data,expand=True,*,budget=None,initial_depth=0):
        if len(data)<4 or len(data)>self.max_bytes: raise ValueError('Invalid buffer size')
        if budget is None: budget={'tables':0,'apparent_bytes':0}
        if type(initial_depth) is not int or not 0<=initial_depth<self.max_depth: raise ValueError('Invalid decode depth')
        if not isinstance(budget,dict) or any(type(budget.get(key)) is not int or not 0<=budget[key]<=maximum for key,maximum in [('tables',100000),('apparent_bytes',67108864)]): raise ValueError('Invalid decode budget')
        def charge(count):
            budget['apparent_bytes']+=count
            if budget['apparent_bytes']>64*1024*1024: raise ValueError('Apparent size limit exceeded')
        def bounds(p,n):
            if p<0 or n<0 or p+n>len(data): raise ValueError('Buffer bounds violation')
        def read(fmt,p):
            width=struct.calcsize(fmt);bounds(p,width)
            if p%width: raise ValueError('Misaligned field')
            return struct.unpack_from('<'+fmt,data,p)[0]
        def indirect(p):
            offset=read('I',p)
            if offset<4: raise ValueError('Invalid offset')
            return p+offset
        def string(p,name):
            start=indirect(p);n=read('I',start);bounds(start+4,n+1);charge(n+5)
            if n>self.string_limits.get(name,self.max_string_bytes): raise ValueError('String limit exceeded')
            if data[start+4+n]!=0: raise ValueError('Missing string terminator')
            return data[start+4:start+4+n].decode('utf-8')
        formats={'Bool':'B','UByte':'B','Byte':'b','UShort':'H','Short':'h','UInt':'I','Int':'i','ULong':'Q','Long':'q','Float':'f','Double':'d'}
        def scalar(t,p):
            base=t['base_type'];v=read(formats[base],p)
            if base=='Bool':
                if v>1: raise ValueError('Invalid bool')
                v=bool(v)
            if base in ('ULong','Long'): v=str(v)
            self.scalar(t,v);return v
        def table(name,p,depth):
            budget['tables']+=1
            if depth>=self.max_depth or budget['tables']>100000: raise ValueError('Verifier resource limit')
            vt=p-read('i',p);size=read('H',vt);object_size=read('H',vt+2)
            if size<4 or size%2 or object_size<4: raise ValueError('Invalid vtable')
            bounds(vt,size);bounds(p,object_size);charge(size+object_size)
            definition=self.metadata['objects'][name];result={}
            for f in definition['fields']:
                if f.get('deprecated'):continue
                slot=4+f['id']*2;offset=read('H',vt+slot) if slot<size else 0;t=f['type'];base=t['base_type']
                if offset==0:
                    if f['required']: raise ValueError('Required '+f['name'])
                    if not f.get('optional') and base not in ('String','Obj','Vector'):
                        v=f['default_real'] if base in ('Float','Double') else f['default_integer']
                        result[f['name']]=str(v) if base in ('ULong','Long') else bool(v) if base=='Bool' else v
                    continue
                width=struct.calcsize(formats[base]) if base in formats else 4
                if offset<4 or offset+width>object_size: raise ValueError('Field outside table')
                field=p+offset
                if base=='Obj': v=table(t['object'],indirect(field),depth+1)
                elif base=='String': v=string(field,f['name'])
                elif base=='Vector':
                    start=indirect(field);n=read('I',start)
                    if n>1000000: raise ValueError('Vector limit')
                    width=struct.calcsize(formats[t['element']]) if t['element'] in formats else 4
                    bounds(start+4,n*width)
                    if (start+4)%width:raise ValueError('Misaligned vector data')
                    charge(4+n*width);v=[]
                    for i in range(n):
                        pos=start+4+i*width
                        v.append(table(t['object'],indirect(pos),depth+1) if t['element']=='Obj' else string(pos,f['name']) if t['element']=='String' else scalar({**t,'base_type':t['element']},pos))
                else: v=scalar(t,field)
                result[f['name']]=v
            return result[definition['attributes']['json_wrapper']] if 'json_wrapper' in definition['attributes'] else result
        identifier=self.metadata.get('identifiers',{}).get(root)
        if identifier and data[4:8]!=identifier.encode('ascii'): raise ValueError('Invalid root identifier')
        value=table(root,indirect(0),initial_depth)
        if root=='OperationRequest':
            self.envelope(value)
            if not expand:return value
            value['parameters']=self.decode_json(self.binding(value),bytes(value['parameters']),budget=budget,initial_depth=initial_depth+1)
        return value


class CatalogDispatch:
    """Select a release codec before decoding its registered nested payload."""
    def __init__(self,current,retained=()):
        self.current=current;self.bindings={}
        for index,(metadata,codec) in enumerate([*retained,current]):
            for key,root in metadata['catalog'].items():
                parts=key.split('|')
                if len(parts)!=2 or not all(parts):raise ValueError('Invalid binding')
                if key in self.bindings:
                    if index<len(retained):raise ValueError('Duplicate retained binding')
                    continue
                registration={'catalog_revision':parts[0],'kind':parts[1],'input_type':metadata['objects'][root]['namespace']+'.'+root,'descriptor_sha256':metadata['descriptor_sha256'],'input_json_schema':{'$ref':'json-schema.json#/$defs/'+root}}
                self.bindings[key]=(codec,registration)
    def selected(self,revision,kind):
        if not isinstance(revision,str) or not isinstance(kind,str) or '|' in revision or '|' in kind or revision+'|'+kind not in self.bindings:raise ValueError('SCHEMA_INCOMPATIBLE')
        return self.bindings[revision+'|'+kind]
    def operation_registration(self,revision,kind):return copy.deepcopy(self.selected(revision,kind)[1])
    def catalog(self):return [copy.deepcopy(self.bindings[key][1]) for key in sorted(self.bindings)]
    def handle(self,value):return self.selected(value.get('catalog_revision',''),value.get('kind',''))[0]
    def encode_json(self,root,value):return (self.handle(value) if root in ('OperationRequest','OperationReceipt') else self.current[1]).encode_json(root,value)
    def decode_json(self,root,data):
        from .releases.common_v1 import inspect
        return (self.handle(inspect(root,data)) if root in ('OperationRequest','OperationReceipt') else self.current[1]).decode_json(root,data)
