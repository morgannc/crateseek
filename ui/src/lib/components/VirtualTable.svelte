<script lang="ts">
  import { onMount, tick } from 'svelte';
  import '../../styles/virtual-table.css';
  import { computeVirtualWindow, sortRows } from '../virtual';
  import type { TableAction, TableColumn, TableRow } from '../table';

  let {
    columns,
    rows,
    row_height = 38,
    loading = false,
    error = null,
    empty_title = '',
    empty_hint = '',
    actions = [],
    selected_id = null,
    on_activate = undefined,
    on_select = undefined,
    on_visible_rows = undefined,
  }: {
    columns: TableColumn[];
    rows: TableRow[];
    row_height?: number;
    loading?: boolean;
    error?: string | null;
    empty_title?: string;
    empty_hint?: string;
    actions?: TableAction[];
    selected_id?: string | null;
    on_activate?: (row: TableRow) => void;
    on_select?: (row: TableRow) => void;
    on_visible_rows?: (rows: TableRow[]) => void;
  } = $props();

  let scrollTop = $state(0);
  let viewportHeight = $state(420);
  let container: HTMLDivElement | undefined = $state();
  let sortIndex = $state<number | null>(null);
  let sortAscending = $state(true);
  let focusedIndex = $state(-1);
  let menu = $state<{ x: number; y: number; row: TableRow } | null>(null);
  const tableId = `vt-${Math.random().toString(36).slice(2, 10)}`;

  let sortedRows = $derived(
    sortIndex === null ? rows : sortRows(rows, sortIndex, sortAscending),
  );
  let windowed = $derived(
    computeVirtualWindow(sortedRows.length, row_height, scrollTop, viewportHeight),
  );
  let visibleRows = $derived(sortedRows.slice(windowed.start, windowed.end));
  let gridTemplate = $derived(
    columns.map((column) => column.width ?? 'minmax(0, 1fr)').join(' '),
  );

  onMount(() => {
    if (!container) return;
    const update = () => {
      if (container) viewportHeight = container.clientHeight || 420;
    };
    update();
    if (typeof ResizeObserver !== 'undefined') {
      const observer = new ResizeObserver(update);
      observer.observe(container);
      return () => observer.disconnect();
    }
  });

  $effect(() => {
    if (focusedIndex >= sortedRows.length) focusedIndex = -1;
  });

  $effect(() => {
    on_visible_rows?.(visibleRows);
  });

  function toggleSort(index: number) {
    if (!columns[index]?.sortable) return;
    if (sortIndex === index) {
      sortAscending = !sortAscending;
    } else {
      sortIndex = index;
      sortAscending = true;
    }
  }

  function onScroll(event: Event) {
    const target = event.currentTarget as HTMLDivElement;
    scrollTop = target.scrollTop;
    viewportHeight = target.clientHeight || viewportHeight;
  }

  function selectRow(row: TableRow) {
    on_select?.(row);
  }

  function activateRow(row: TableRow) {
    selectRow(row);
    if (on_activate) {
      on_activate(row);
    } else if (actions.length > 0) {
      actions[0].action(row);
    }
  }

  function openRowMenu(event: MouseEvent, row: TableRow) {
    event.preventDefault();
    selectRow(row);
    menu = { x: Math.min(event.clientX, window.innerWidth - 200), y: Math.min(event.clientY, window.innerHeight - 220), row };
  }

  async function moveFocus(to: number) {
    if (sortedRows.length === 0) return;
    const next = Math.max(0, Math.min(sortedRows.length - 1, to));
    focusedIndex = next;
    if (container) {
      const top = next * row_height;
      const bottom = top + row_height;
      if (top < container.scrollTop) {
        container.scrollTop = top;
        scrollTop = top;
      } else if (bottom > container.scrollTop + container.clientHeight) {
        container.scrollTop = bottom - container.clientHeight;
        scrollTop = container.scrollTop;
      }
    }
    await tick();
    document.getElementById(`${tableId}-row-${next}`)?.focus();
  }

  function onRowKey(event: KeyboardEvent, row: TableRow, index: number) {
    switch (event.key) {
      case 'Enter':
      case ' ':
        event.preventDefault();
        activateRow(row);
        break;
      case 'ArrowDown':
        event.preventDefault();
        void moveFocus(index + 1);
        break;
      case 'ArrowUp':
        event.preventDefault();
        void moveFocus(index - 1);
        break;
      case 'PageDown':
        event.preventDefault();
        void moveFocus(index + Math.max(1, Math.floor(viewportHeight / row_height)));
        break;
      case 'PageUp':
        event.preventDefault();
        void moveFocus(index - Math.max(1, Math.floor(viewportHeight / row_height)));
        break;
      case 'Home':
        event.preventDefault();
        focusedIndex = index;
        void moveFocus(0);
        break;
      case 'End':
        event.preventDefault();
        void moveFocus(sortedRows.length - 1);
        break;
      case 'ContextMenu':
        event.preventDefault();
        if (actions.length > 0) {
          const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
          selectRow(row);
          menu = { x: rect.left + 24, y: rect.top + 16, row };
        }
        break;
      case 'Escape':
        menu = null;
        break;
      default:
        if (event.shiftKey && event.key === 'F10' && actions.length > 0) {
          event.preventDefault();
          const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
          selectRow(row);
          menu = { x: rect.left + 24, y: rect.top + 16, row };
        }
    }
  }
</script>

<svelte:window onclick={() => (menu = null)} onkeydown={(event) => { if (event.key === 'Escape') menu = null; }} />

{#if loading}
  <div class="vt-state" aria-live="polite">
    <span class="vt-pulse"></span>
    <span>{empty_title}</span>
  </div>
{:else if error}
  <div class="vt-state error" role="alert">
    <strong>{error}</strong>
  </div>
{:else if rows.length === 0}
  <div class="vt-state empty">
    <strong>{empty_title}</strong>
    {#if empty_hint}<p>{empty_hint}</p>{/if}
  </div>
{:else}
  <div
    class="virtual-table"
    role="table"
    aria-rowcount={sortedRows.length}
    bind:this={container}
    onscroll={onScroll}
  >
    <div class="vt-head" role="row" style:grid-template-columns={gridTemplate}>
      {#each columns as column, index (column.label)}
        <button
          type="button"
          class="vt-th"
          role="columnheader"
          class:right={column.align === 'right'}
          aria-sort={sortIndex === index ? (sortAscending ? 'ascending' : 'descending') : 'none'}
          disabled={!column.sortable}
          onclick={() => toggleSort(index)}
        >
          <span>{column.label}</span>
          {#if sortIndex === index}
            <span class="sort-mark" aria-hidden="true">{sortAscending ? '▲' : '▼'}</span>
          {/if}
        </button>
      {/each}
    </div>
    <div class="vt-body" style:height={`${windowed.totalHeight}px`} role="rowgroup">
      <div style:transform={`translateY(${windowed.topPadding}px)`}>
        {#each visibleRows as row, offset (row.id)}
          {@const index = windowed.start + offset}
          <div
            id={`${tableId}-row-${index}`}
            class="vt-row"
            class:selected={selected_id === row.id}
            class:focused={focusedIndex === index}
            role="row"
            tabindex="0"
            style:height={`${row_height}px`}
            style:grid-template-columns={gridTemplate}
            onfocus={() => (focusedIndex = index)}
            onclick={() => selectRow(row)}
            ondblclick={() => activateRow(row)}
            onkeydown={(event) => onRowKey(event, row, index)}
            oncontextmenu={(event) => openRowMenu(event, row)}
          >
            {#each columns as column, columnIndex (column.label)}
              {@const value = row.cells[columnIndex] ?? null}
              <div
                class="vt-cell"
                class:right={column.align === 'right'}
                role="cell"
                title={value === null ? '' : String(value)}
              >
                {value === null || value === '' ? '—' : value}
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>
  </div>
{/if}

{#if menu && actions.length > 0}
  <div class="vt-menu" role="menu" style:left={`${menu.x}px`} style:top={`${menu.y}px`}>
    {#each actions as item (item.label)}
      {@const disabled = item.disabled?.(menu.row) ?? false}
      <button
        type="button"
        role="menuitem"
        disabled={disabled}
        onclick={(event) => {
          event.stopPropagation();
          item.action(menu!.row);
          menu = null;
        }}
      >
        {item.label}
      </button>
    {/each}
  </div>
{/if}
