export type Language = 'en' | 'ru';
export type Theme = 'system' | 'light' | 'dark';
export type EngineStatus = { ready: boolean; python: string; providers: string[]; protocol: number; error: string | null };
export type Box = [number, number, number, number];
export type Face = {id: string; bbox: Box; landmarks: [number, number][]; score: number; imageRevision: number};
export type Group = {id: string; color: string; number: number; sourceFaceId: string; targetFaceIds: string[]};
export type Job = {id: string; originalRevision: number; stockRevision: number; groups: Group[]; bundleVersion: string; mode: 'preview'|'full'; settings: {restoration:number; feather:number; blend:number}; status: 'pending'|'processing'|'cancelled'|'failed'|'complete'};
export type Result = {jobId: string; revision: number; imageId: string; width: number; height: number; timings: Record<string,number>};
