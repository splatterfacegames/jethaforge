import { createWindowHostSession, type WindowHostOptions } from './session';
export interface TauriWindowHostOptions extends WindowHostOptions {
 invoke:<T>(command:string,args?:Record<string,unknown>)=>Promise<T>;
}
/** Native windows are created by the plugin; JS has no arbitrary URL/window capability. */
export function createTauriWindowHost({invoke,...options}:TauriWindowHostOptions){
 return createWindowHostSession({...options,exchange:async bytes=>Uint8Array.from(await invoke<number[]>('plugin:tools-frontend-host|exchange',{bytes:Array.from(bytes)}))});
}
