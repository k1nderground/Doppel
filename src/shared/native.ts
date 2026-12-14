import { invoke } from '@tauri-apps/api/core';
import type {EngineStatus} from './contracts';
export const engineStatus=()=>invoke<EngineStatus>('engine_status');
