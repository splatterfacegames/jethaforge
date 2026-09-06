import { it,expect } from 'vitest';
import { commonCodec } from './index';
it('encodes common bulk records without an application registry',()=>{
 const value={schema:'frame/v1',source_revision:'r',mesh_revision:'m',sequence:'18446744073709551615',positions:[0,1,2],producer:'shared-library-test'};
 expect(commonCodec.decodeJson('Frame',commonCodec.encodeJson('Frame',value)).sequence).toBe(value.sequence);
 expect(Object.keys(commonCodec.catalog)).toHaveLength(0);
});
