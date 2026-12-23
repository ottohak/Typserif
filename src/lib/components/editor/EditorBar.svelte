<script lang="ts">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import Icon from '@iconify/svelte/dist/OfflineIcon.svelte';
	import PreviewControls from './PreviewControls.svelte';

	let { children }: { children: Snippet } = $props();

	// On phones the tool row is close to 1000px wide. Instead of hiding most of it
	// behind a horizontal scroll it starts collapsed and opens as a wrapping row.
	const narrowScreen = new MediaQuery('max-width: 767px');
	let expanded = $state(false);
	let showTools = $derived(!narrowScreen.current || expanded);

	let tools = $state<HTMLDivElement | null>(null);
	let hiddenStart = $state(false);
	let hiddenEnd = $state(false);

	function measureOverflow() {
		if (!tools) return;
		hiddenStart = tools.scrollLeft > 1;
		hiddenEnd = tools.scrollLeft + tools.clientWidth < tools.scrollWidth - 1;
	}

	function scrollSideways(event: WheelEvent) {
		if (!tools || event.deltaX !== 0 || tools.scrollWidth <= tools.clientWidth) return;
		event.preventDefault();
		tools.scrollLeft += event.deltaY;
	}

	$effect(() => {
		if (!tools) return;
		const element = tools;
		const observer = new ResizeObserver(measureOverflow);
		observer.observe(element);
		for (const child of element.children) observer.observe(child);
		element.addEventListener('wheel', scrollSideways, { passive: false });
		measureOverflow();
		return () => {
			observer.disconnect();
			element.removeEventListener('wheel', scrollSideways);
		};
	});
</script>

<div class="flex items-center gap-3 px-3 py-1.5 md:px-4" class:flex-wrap={narrowScreen.current && expanded}>
	{#if narrowScreen.current}
		<button
			type="button"
			onclick={() => (expanded = !expanded)}
			aria-expanded={expanded}
			title={expanded ? 'Hide formatting tools' : 'Formatting tools'}
			class="flex shrink-0 items-center gap-1 rounded border border-[var(--theme-border)] px-2 py-1 text-[11px] font-semibold text-[var(--color-ink-muted)] hover:text-[var(--color-ink)] hover:bg-[var(--color-surface-sunken)] transition-colors"
		>
			<Icon icon="mdi:format-bold" class="text-base" />
			Format
			<Icon icon={expanded ? 'mdi:chevron-up' : 'mdi:chevron-down'} class="text-xs" />
		</button>
	{/if}
	{#if showTools}
		<div
			bind:this={tools}
			onscroll={measureOverflow}
			class="editor-bar-tools flex min-w-0 items-center {narrowScreen.current
				? 'order-last w-full flex-wrap gap-x-3 gap-y-1'
				: 'flex-1 gap-4 overflow-x-auto no-scrollbar whitespace-nowrap'}"
			class:fade-start={!narrowScreen.current && hiddenStart}
			class:fade-end={!narrowScreen.current && hiddenEnd}
		>
			{@render children()}
		</div>
	{/if}
	<div class="ml-auto w-px h-4 shrink-0 bg-[var(--color-line)] md:ml-0"></div>
	<PreviewControls />
</div>

<style>
	.editor-bar-tools > :global(*) {
		flex-shrink: 0;
	}

	.fade-start {
		mask-image: linear-gradient(to right, transparent, black 2rem);
	}

	.fade-end {
		mask-image: linear-gradient(to left, transparent, black 2rem);
	}

	.fade-start.fade-end {
		mask-image: linear-gradient(to right, transparent, black 2rem, black calc(100% - 2rem), transparent);
	}

	@media (max-width: 767px) {
		.editor-bar-tools > :global(*) {
			flex-shrink: 1;
			min-width: 0;
		}
	}
</style>
