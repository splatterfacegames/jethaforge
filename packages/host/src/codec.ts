import { createCodec } from '../../contracts/src/projection';
import { metadata } from './generated/metadata';
export const hostCodec = createCodec(metadata);
