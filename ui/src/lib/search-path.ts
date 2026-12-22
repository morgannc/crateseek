export interface SplitSearchPath {
  folder: string;
  file: string;
}

export function splitSearchPath(path: string): SplitSearchPath {
  const trimmed = path.replace(/[\\/]+$/, '');
  const index = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
  if (index < 0) return { folder: '', file: trimmed };
  const folder = trimmed.slice(0, index).replace(/[\\/]+$/, '');
  return { folder, file: trimmed.slice(index + 1) };
}
