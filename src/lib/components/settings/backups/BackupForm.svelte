<script lang="ts">
    import { untrack } from 'svelte';
    import Modal from '#lib/components/Modal.svelte';
    import { inputClass, primaryButtonClass, secondaryButtonClass } from '#lib/ts/ui/settings';
    import { parseS3Location, type BackupDraft } from '#lib/ts/integrations/backups';

    let { draft: initialDraft, owners, folderRoot = '', editing, onSave, onClose }: {
        draft: BackupDraft;
        owners: { id: string; label: string }[];
        folderRoot?: string;
        editing: boolean;
        onSave: (draft: BackupDraft) => Promise<void>;
        onClose: () => void;
    } = $props();

    let draft = $state(untrack(() => ({ ...initialDraft })));
    let s3 = $state(untrack(() => parseS3Location(initialDraft.kind === 's3' ? initialDraft.location : '')));
    let webdavUrl = $state(untrack(() => (initialDraft.kind === 'webdav' ? initialDraft.location : '')));
    let folderName = $state(untrack(() => (initialDraft.kind === 'folder' ? initialDraft.location : '')));
    let location = $derived(
        draft.kind === 's3' ? JSON.stringify(s3) : draft.kind === 'folder' ? folderName.trim().replace(/^\/+|\/+$/g, '') : webdavUrl.trim()
    );
    let keepsSecret = $derived(
        draft.kind !== 'folder' &&
            editing &&
            draft.kind === initialDraft.kind &&
            location === initialDraft.location &&
            draft.username.trim() === initialDraft.username
    );
    let secretHint = $derived(keepsSecret ? 'Leave empty to keep the current one' : editing ? 'Enter it again for the new place' : '');
    let saving = $state(false);
    let errorMessage = $state('');

    const fieldClass = 'flex flex-col gap-1 text-xs font-medium text-[var(--color-ink-muted)]';

    async function submit(event: SubmitEvent) {
        event.preventDefault();
        saving = true;
        errorMessage = '';
        try {
            await onSave({ ...draft, location, username: draft.kind === 'folder' ? '' : draft.username, secret: draft.kind === 'folder' ? '' : draft.secret });
        } catch (error) {
            errorMessage = (error as Error).message;
        }
        saving = false;
    }
</script>

<Modal title={editing ? 'Edit backup' : 'New backup'} icon="mdi:cloud-upload-outline" width="max-w-lg" onclose={onClose}>
    <form id="backup-form" onsubmit={submit} class="flex flex-col gap-3">
        <label class={fieldClass}>Name<input bind:value={draft.name} required maxlength="60" placeholder="Nextcloud" class={inputClass} /></label>
        {#if owners.length > 1 && !editing}
            <label class={fieldClass}>
                What to back up
                <select bind:value={draft.account_id} class={inputClass}>
                    {#each owners as owner (owner.id)}<option value={owner.id}>{owner.label}</option>{/each}
                </select>
            </label>
        {/if}
        <label class={fieldClass}>
            Where
            <select bind:value={draft.kind} class={inputClass}>
                <option value="webdav">WebDAV (Nextcloud, ownCloud, a NAS)</option>
                <option value="s3">S3-compatible (AWS, Backblaze B2, Cloudflare R2, MinIO)</option>
                <option value="folder">Folder on this server</option>
            </select>
        </label>
        {#if draft.kind === 'webdav'}
            <label class={fieldClass}>Folder address<input bind:value={webdavUrl} required type="url" placeholder="https://cloud.example.com/remote.php/dav/files/me/Backups/" class="{inputClass} !max-w-none" /></label>
            <label class={fieldClass}>Username<input bind:value={draft.username} required autocomplete="off" class={inputClass} /></label>
            <label class={fieldClass}>Password or app password<input bind:value={draft.secret} type="password" required={!keepsSecret} autocomplete="new-password" placeholder={secretHint} class={inputClass} /></label>
        {:else if draft.kind === 'folder'}
            <label class={fieldClass}>
                Folder name
                <input bind:value={folderName} maxlength="200" autocomplete="off" placeholder="my-drive" class={inputClass} />
            </label>
            <p class="text-xs text-[var(--color-ink-muted)]">
                The drive goes into <code class="break-all">{folderRoot || 'the backup folder'}{folderName.trim() ? `/${folderName.trim().replace(/^\/+|\/+$/g, '')}` : ''}</code> on the server as plain files: <code>Drive/…</code> with your documents as .typ and .tex files, projects as folders and uploads as they are. Every backup replaces what is there, so the folder always shows the current state. Leave the name empty to use the backup folder itself, or set <code>BACKUP_DIR</code> to store it somewhere else. Letters, numbers, dashes, underscores, spaces and slashes are allowed.
            </p>
        {:else}
            <label class={fieldClass}>Endpoint<input bind:value={s3.endpoint} required type="url" placeholder="https://s3.us-west-002.backblazeb2.com" class="{inputClass} !max-w-none" /></label>
            <div class="flex gap-2">
                <label class="{fieldClass} flex-1">Bucket<input bind:value={s3.bucket} required class={inputClass} /></label>
                <label class="{fieldClass} flex-1">Region<input bind:value={s3.region} placeholder="us-east-1" class={inputClass} /></label>
            </div>
            <label class={fieldClass}>Folder in the bucket<input bind:value={s3.prefix} placeholder="typserif" class={inputClass} /></label>
            <label class={fieldClass}>Access key ID<input bind:value={draft.username} required autocomplete="off" class={inputClass} /></label>
            <label class={fieldClass}>Secret access key<input bind:value={draft.secret} type="password" required={!keepsSecret} autocomplete="new-password" placeholder={secretHint} class={inputClass} /></label>
        {/if}
        <div class="flex gap-2">
            <label class="{fieldClass} flex-1">
                How often
                <select bind:value={draft.schedule} class={inputClass}><option value="hourly">Every hour</option><option value="daily">Every day</option><option value="weekly">Every week</option></select>
            </label>
            {#if draft.kind !== 'folder'}
                <label class="{fieldClass} flex-1">Keep the last<input bind:value={draft.keep_count} type="number" min="1" max="60" class={inputClass} /></label>
            {/if}
        </div>
        {#if errorMessage}<p class="text-xs text-[var(--color-danger)]">{errorMessage}</p>{/if}
    </form>
    {#snippet footer()}
        <button type="button" onclick={onClose} class={secondaryButtonClass}>Cancel</button>
        <button type="submit" form="backup-form" disabled={saving} class={primaryButtonClass}>{saving ? 'Saving...' : 'Save backup'}</button>
    {/snippet}
</Modal>
