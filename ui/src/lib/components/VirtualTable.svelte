<script lang="ts">
  import { onMount, tick } from 'svelte';
  import '../../styles/virtual-table.css';
  import { computeVirtualWindow, menuFocusIndex, sortRows } from '../virtual';
  import type { TableAction, TableColumn, TableRow } from '../table';

  let {
    columns,
    rows,
    row_height = 38,
    loading = false,
    error = null,
    empty_title = '',
    empty_hint = '',
    label = '',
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
    label?: string;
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
  let menuIndex = $state(-1);
  let menuEl: HTMLDivElement | undefined = $state();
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

  function menuActions(row: TableRow): TableAction[] {
    return actions.filter((item) => !(item.hidden?.(row) ?? false));
  }

  function menuDisabled(row: TableRow): boolean[] {
    return menuActions(row).map((item) => item.disabled?.(row) ?? false);
  }

  async function focusMenuItem(index: number) {
    menuIndex = index;
    await tick();
    const items = menuEl?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]');
    if (items && index >= 0 && index < items.length) items[index].focus();
    else menuEl?.focus();
  }

  async function restoreRowFocus(rowId: string) {
    await tick();
    const index = sortedRows.findIndex((row) => row.id === rowId);
    if (index >= 0) document.getElementById(`${tableId}-row-${index}`)?.focus();
  }

  function closeMenu(restoreFocus = false) {
    const row = menu?.row;
    menu = null;
    menuIndex = -1;
    if (restoreFocus && row) void restoreRowFocus(row.id);
  }

  async function openMenu(x: number, y: number, row: TableRow) {
    selectRow(row);
    if (menuActions(row).length === 0) return;
    menu = {
      x: Math.max(0, Math.min(x, window.innerWidth - 200)),
      y: Math.max(0, Math.min(y, window.innerHeight - 220)),
      row,
    };
    menuIndex = -1;
    await tick();
    await focusMenuItem(menuFocusIndex(menuDisabled(row), -1, 'ArrowDown'));
  }

  function openRowMenu(event: MouseEvent, row: TableRow) {
    event.preventDefault();
    void openMenu(event.clientX, event.clientY, row);
  }

  async function onMenuKey(event: KeyboardEvent) {
    if (!menu) return;
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      event.stopPropagation();
      closeMenu(true);
      return;
    }
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      event.stopPropagation();
      activateMenuItem(menuIndex);
      return;
    }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp' || event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      event.stopPropagation();
      const next = menuFocusIndex(menuDisabled(menu.row), menuIndex, event.key);
      if (next >= 0) await focusMenuItem(next);
    }
  }

  function activateMenuItem(index: number) {
    if (!menu) return;
    const item = menuActions(menu.row)[index];
    if (!item) return;
    const row = menu.row;
    if (item.disabled?.(row) ?? false) return;
    menu = null;
    menuIndex = -1;
    item.action(row);
    void restoreRowFocus(row.id);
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
          void openMenu(rect.left + 24, rect.top + 16, row);
        }
        break;
      case 'Escape':
        closeMenu(true);
        break;
      default:
        if (event.shiftKey && event.key === 'F10' && actions.length > 0) {
          event.preventDefault();
          const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
          void openMenu(rect.left + 24, rect.top + 16, row);
        }
    }
  }
</script>

<svelte:window onclick={() => { if (menu) closeMenu(); }} />

{#if loading}
  <div class="vt-state" aria-live="polite" aria-busy="true">
    <span class="vt-pulse" aria-hidden="true"></span>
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
    aria-label={label || undefined}
    aria-rowcount={sortedRows.length}
    bind:this={container}
    onscroll={onScroll}
  >
    <div class="vt-head" role="row" style:grid-template-columns={gridTemplate}>
      {#each columns as column, index (column.label)}
        <button
          type="button"
          class={`vt-th${column.align === 'right' ? ' right' : ''}`}
          role="columnheader"
          aria-sort={column.sortable
            ? sortIndex === index
              ? sortAscending
                ? 'ascending'
                : 'descending'
              : 'none'
            : undefined}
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
          {const index = $derived(windowed.start + offset)}
          <div
            id={`${tableId}-row-${index}`}
            class={`vt-row${selected_id === row.id ? ' selected' : ''}${focusedIndex === index ? ' focused' : ''}`}
            role="row"
            aria-selected={selected_id === row.id}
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
              {const value = $derived(row.cells[columnIndex] ?? null)}
              {const cellTitle = $derived(row.titles?.[columnIndex] ?? (value === null ? '' : String(value)))}
              <div
                class={`vt-cell${column.align === 'right' ? ' right' : ''}`}
                role="cell"
                title={cellTitle}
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
  <div
    class="vt-menu"
    role="menu"
    tabindex="-1"
    style:left={`${menu.x}px`}
    style:top={`${menu.y}px`}
    bind:this={menuEl}
    onkeydown={onMenuKey}
  >
    {#each menuActions(menu.row) as item, index (item.label)}
      {const disabled = $derived(item.disabled?.(menu.row) ?? false)}
      <button
        type="button"
        role="menuitem"
        tabindex="-1"
        disabled={disabled}
        onfocus={() => (menuIndex = index)}
        onclick={(event) => {
          event.stopPropagation();
          activateMenuItem(index);
        }}
      >
        {item.label}
      </button>
    {/each}
  </div>
{/if}
