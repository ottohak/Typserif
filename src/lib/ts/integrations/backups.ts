export type BackupKind = 's3' | 'webdav' | 'folder';
export type BackupSchedule = 'hourly' | 'daily' | 'weekly';

export interface BackupTarget {
    id: string;
    account_id: string;
    owner_name: string | null;
    name: string;
    kind: BackupKind;
    location: string;
    username: string | null;
    schedule: BackupSchedule;
    keep_count: number;
    last_run_at: string | null;
    last_status: string | null;
}

export interface S3Location {
    endpoint: string;
    bucket: string;
    region: string;
    prefix: string;
}

export interface BackupDraft {
    account_id: string;
    name: string;
    kind: BackupKind;
    location: string;
    username: string;
    secret: string;
    schedule: BackupSchedule;
    keep_count: number;
}

async function request<T>(url: string, method = 'GET', body?: unknown): Promise<T> {
    const res = await fetch(url, {
        method,
        headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
        body: body === undefined ? undefined : JSON.stringify(body)
    });
    if (!res.ok) throw new Error((await res.text()) || 'Request failed');
    return res.status >= 201 && res.status <= 204 ? (undefined as T) : res.json();
}

export const fetchBackupTargets = () => request<BackupTarget[]>('/api/backups');
export const fetchBackupFolder = () => request<{ folder: string }>('/api/backups/folder');
export const createBackupTarget = (draft: BackupDraft) => request<void>('/api/backups', 'POST', draft);
export const updateBackupTarget = (id: string, draft: BackupDraft) => request<void>(`/api/backups/${encodeURIComponent(id)}`, 'PUT', draft);
export const deleteBackupTarget = (id: string) => request<void>(`/api/backups/${encodeURIComponent(id)}`, 'DELETE');
export const runBackupNow = (id: string) => request<void>(`/api/backups/${encodeURIComponent(id)}/run`, 'POST');

export function parseS3Location(location: string): S3Location {
    try {
        return { endpoint: '', bucket: '', region: '', prefix: '', ...JSON.parse(location) };
    } catch {
        return { endpoint: '', bucket: '', region: '', prefix: '' };
    }
}

export function describeLocation(target: BackupTarget, folderRoot = '') {
    if (target.kind === 'webdav') return target.location;
    if (target.kind === 'folder') {
        const base = folderRoot.replace(/\/+$/, '');
        if (!target.location) return base || 'Backup folder on this server';
        return base ? `${base}/${target.location}` : target.location;
    }
    const location = parseS3Location(target.location);
    return `${location.bucket}${location.prefix ? `/${location.prefix}` : ''} on ${location.endpoint}`;
}
