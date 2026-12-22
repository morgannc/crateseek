import type { CellValue } from './virtual';

export type { CellValue } from './virtual';

export interface TableRow {
  id: string;
  cells: CellValue[];
  raw?: unknown;
}

export interface TableColumn {
  label: string;
  sortable?: boolean;
  align?: 'left' | 'right';
  width?: string;
}

export interface TableAction {
  label: string;
  action: (row: TableRow) => void;
  disabled?: (row: TableRow) => boolean;
}
