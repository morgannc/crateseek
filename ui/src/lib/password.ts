export interface PasswordSettings {
  username: string;
  first_run_complete: boolean;
  password_available: boolean;
  password_saved: boolean;
}

export function requiresPasswordPrompt(settings: PasswordSettings): boolean {
  return (
    settings.first_run_complete &&
    settings.username.trim().length > 0 &&
    !settings.password_available &&
    !settings.password_saved
  );
}
