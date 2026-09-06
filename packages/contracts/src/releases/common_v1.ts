import {createCodec} from './v1';
import {metadata} from './common_v1_metadata';
const descriptor:any=structuredClone(metadata);
// Descriptor-derived alias keeps nested parameters opaque without changing the frozen normalizer.
descriptor.objects.DispatchRequest=descriptor.objects.OperationRequest;
descriptor.identifiers.DispatchRequest=descriptor.identifiers.OperationRequest;
const codec=createCodec(descriptor);
export function inspectCommonV1(root:string,bytes:Uint8Array){
 if(root!=='OperationRequest'&&root!=='OperationReceipt')throw Error('PROTOCOL_INCOMPATIBLE: unsupported envelope root');
 const value=codec.decodeJson(root==='OperationRequest'?'DispatchRequest':root,bytes);
 if(root==='OperationRequest'&&(value.schema!=='app.operation-request/v1'||value.protocol_version!=='1'))throw Error('PROTOCOL_INCOMPATIBLE');
 return value;
}
