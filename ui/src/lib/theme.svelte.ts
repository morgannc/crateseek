export type Theme = 'dark' | 'light';

let current = $state<Theme>('dark');

function apply(theme: Theme): void {
  if (typeof document !== 'undefined') {
    document.documentElement.dataset.theme = theme;
  }
}

export function theme(): Theme {
  return current;
}

export function setTheme(next: Theme): void {
  current = next;
  apply(next);
  if (typeof localStorage !== 'undefined') {
    localStorage.setItem('crateseek.theme', next);
  }
}

export function toggleTheme(): void {
  setTheme(current === 'dark' ? 'light' : 'dark');
}

export function initTheme(): void {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('crateseek.theme');
    if (saved === 'dark' || saved === 'light') {
      current = saved;
    }
  }
  apply(current);
}
